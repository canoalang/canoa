// npm/canoa/src/bun.ts: the export "canoa/bun", a plugin of the Bun runtime.
import { acquire, describe, findProject } from "./service.js";
const where = (d) => `${d.path}:${d.line}:${d.column + 1}: ${describe(d)}`;
/** Use it in a preload file: `plugin(await canoa())`. */
export default async function canoa() {
    const service = acquire(findProject(process.cwd()));
    const mode = process.env["NODE_ENV"] === "production" ? "release" : "debug";
    const project = await service.request("project");
    const errors = project.diagnostics.filter((d) => d.severity === "error");
    if (errors.length > 0)
        throw new Error(errors.map(where).join("\n"));
    const runtime = await service.request("runtime", { platform: "bun", mode });
    return {
        name: "canoa",
        setup(build) {
            build.module("virtual:canoa/runtime", () => ({ contents: runtime.code, loader: "js" }));
            build.module("virtual:canoa/host", () => {
                const root = project.packages[0];
                if (!root)
                    throw new Error(project.diagnostics.map(where).join("\n"));
                return { contents: `export * from ${JSON.stringify(`${root.src}/host.ts`)};`, loader: "js" };
            });
            build.onLoad({ filter: /\.(?:cn|canoa)$/ }, async (args) => {
                const path = args.path.replaceAll("\\", "/");
                const answer = await service.request("transform", { path, platform: "bun", mode });
                for (const d of answer.diagnostics)
                    if (d.severity === "warning")
                        console.warn(where(d));
                const errors = answer.diagnostics.filter((d) => d.severity === "error");
                if (answer.code === null || errors.length > 0)
                    throw new Error(errors.map(where).join("\n"));
                const map = Buffer.from(JSON.stringify(answer.map), "utf8").toString("base64");
                return { contents: `${answer.code}\n//# sourceMappingURL=data:application/json;base64,${map}\n`, loader: "js" };
            });
        },
    };
}
