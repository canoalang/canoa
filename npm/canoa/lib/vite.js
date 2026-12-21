// npm/canoa/src/vite.ts: the export "canoa/vite".
import { readFileSync } from "node:fs";
import path from "node:path";
import { searchForWorkspaceRoot } from "vite";
import { acquire, describe, findProject, release, ServiceError, } from "./service.js";
const SOURCE = /\.(?:cn|canoa)$/;
const RUNTIME = "virtual:canoa/runtime";
const HOST = "virtual:canoa/host";
const RESOLVED_RUNTIME = "\0virtual:canoa/runtime";
const VERSION = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version;
export default function canoa() {
    let dir = "";
    let project;
    let mode = "debug";
    let service;
    let lastUpdate;
    const use = () => {
        if (!service?.running)
            service = acquire(dir);
        return service;
    };
    const platformOf = (consumer) => consumer === "server" ? project.serverPlatform : "browser";
    const position = (d) => ({ line: d.line, column: d.column });
    const isProjectFile = (file) => project.packages.some((p) => path.resolve(p.dir, "canoa.json") === path.resolve(file));
    /** Sends one `update` for one change of the disk, also when several environments ask. */
    const update = (key, file, text) => {
        if (lastUpdate?.key !== key) {
            const changed = text().then((t) => use().request("update", { path: file, text: t }));
            lastUpdate = { key, changed: changed.then((answer) => answer.changed) };
        }
        return lastUpdate.changed;
    };
    return {
        name: "canoa",
        enforce: "pre",
        async config(user, env) {
            if (env.isPreview)
                return;
            const root = path.resolve(user.root ?? process.cwd());
            dir = findProject(root);
            try {
                project = await use().request("project");
                if (project.version !== VERSION && !process.env["CANOA_BINARY"]) {
                    throw new Error(`canoa: the executable is version ${project.version} and the package canoa is ${VERSION}. Run the install again.`);
                }
                const stops = project.diagnostics.filter((d) => d.severity === "error" && (env.command === "build" || d.code.startsWith("CN5")));
                if (stops.length > 0)
                    throw new Error(stops.map((d) => `${d.path}:${d.line}:${d.column + 1}: ${describe(d)}`).join("\n"));
            }
            catch (error) {
                // A config that throws gets no closeBundle, so it releases the service of `use` here (section 5.7, rule 4).
                service = undefined;
                release(dir);
                throw error;
            }
            const sources = project.packages.slice(1).map((p) => p.src);
            return {
                optimizeDeps: { include: project.optimize },
                server: {
                    fs: { allow: user.server?.fs?.allow ? sources : [searchForWorkspaceRoot(root), ...sources] },
                    watch: { ignored: ["**/.canoa/**"] },
                },
            };
        },
        configResolved(config) {
            mode = config.mode === "production" ? "release" : "debug";
            // Each dev server (not `vite preview`, which has no project) holds the service until its closeServer (CD-npm-44).
            if (config.command === "serve" && project)
                acquire(dir);
        },
        configureServer(server) {
            for (const p of project?.packages ?? [])
                server.watcher.add([p.src, path.join(p.dir, "canoa.json")]);
        },
        resolveId: {
            filter: { id: /^virtual:canoa\/(?:runtime|host)$/ },
            handler(id) {
                if (id === RUNTIME)
                    return RESOLVED_RUNTIME;
                if (id === HOST)
                    return `${project.packages[0].src}/host.ts`;
                return undefined;
            },
        },
        load: {
            filter: { id: /^\0virtual:canoa\/runtime$/ },
            async handler(id) {
                if (id !== RESOLVED_RUNTIME)
                    return;
                const platform = platformOf(this.environment?.config.consumer);
                try {
                    const runtime = await use().request("runtime", { platform, mode });
                    return { code: runtime.code, map: null, moduleType: "js" };
                }
                catch (error) {
                    if (error instanceof ServiceError)
                        this.error(error.message);
                    throw error;
                }
            },
        },
        transform: {
            filter: { id: SOURCE },
            async handler(_code, id) {
                if (!SOURCE.test(id))
                    return;
                const platform = platformOf(this.environment?.config.consumer);
                const answer = await use().request("transform", { path: id, platform, mode });
                for (const d of answer.diagnostics)
                    if (d.severity === "warning")
                        this.warn(describe(d), position(d));
                const error = answer.diagnostics.find((d) => d.severity === "error");
                if (error && !SOURCE.test(error.path))
                    this.error(`${error.path}: ${describe(error)}`);
                if (error)
                    this.error(describe(error), position(error));
                if (answer.code === null)
                    this.error("canoa: the service gave no code for this module.");
                return { code: answer.code, map: answer.map, moduleType: "js" };
            },
        },
        async hotUpdate({ type, file, read, server, timestamp }) {
            const key = `${type}:${file}:${timestamp}`;
            if (path.basename(file) === "canoa.json" && project && isProjectFile(file)) {
                const first = lastUpdate?.key !== key;
                await update(key, file, async () => (type === "delete" ? null : await read()));
                if (first)
                    await server.restart();
                return [];
            }
            if (!SOURCE.test(file))
                return;
            const changed = await update(key, file, async () => (type === "delete" ? null : await read()));
            const graph = this.environment.moduleGraph;
            const seen = new Set();
            for (const p of changed) {
                const modules = p === RUNTIME ? [graph.getModuleById(RESOLVED_RUNTIME)] : [...(graph.getModulesByFile(p) ?? [])];
                for (const m of modules)
                    if (m)
                        graph.invalidateModule(m, seen, timestamp, true);
            }
            if (changed.length > 0) {
                this.environment.hot.send({ type: "full-reload" });
            }
            return [];
        },
        closeServer() {
            release(dir);
        },
        closeBundle() {
            if (!service)
                return;
            service = undefined;
            release(dir);
        },
    };
}
