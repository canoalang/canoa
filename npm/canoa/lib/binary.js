import { createRequire } from "node:module";
import path from "node:path";
const require = createRequire(import.meta.url);
const SCOPE = "@canoa";
export function platformPackage() {
    return `${SCOPE}/cli-${process.platform}-${process.arch}`;
}
export function binaryPath() {
    const override = process.env.CANOA_BINARY;
    if (override)
        return override;
    const pkg = platformPackage();
    let dir;
    try {
        dir = path.dirname(require.resolve(`${pkg}/package.json`));
    }
    catch {
        const systems = Object.keys(require("../package.json").optionalDependencies ?? {})
            .map(name => name.slice(`${SCOPE}/cli-`.length));
        throw new Error([
            `canoa: the package ${pkg} is not installed, so the canoa executable was not found.`,
            `This package supports: ${systems.join(", ") || "no bundled platforms"}.`,
            "Install again with optional dependencies enabled, on the system where Canoa will run.",
            "Do not copy node_modules from another system. If needed, regenerate its platform lockfile entries.",
            "Or set CANOA_BINARY to the path of a canoa executable.",
        ].join("\n"));
    }
    const { version } = require("../package.json");
    const found = require(`${pkg}/package.json`).version;
    if (found !== version) {
        throw new Error([
            `canoa: the package ${pkg} has the version ${found}, and canoa has the version ${version}.`,
            "Remove node_modules and install again, or set CANOA_BINARY to the path of a canoa executable.",
        ].join("\n"));
    }
    const exe = path.join(dir, process.platform === "win32" ? "canoa.exe" : "canoa");
    return process.platform === "win32" && exe.length >= 248 ? `\\\\?\\${exe}` : exe;
}
