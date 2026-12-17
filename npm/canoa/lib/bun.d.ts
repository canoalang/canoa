/** The part of Bun's plugin builder that this plugin uses. */
export interface BunPluginBuilder {
    module(specifier: string, callback: () => {
        contents: string;
        loader: "js";
    }): void;
    onLoad(options: {
        filter: RegExp;
    }, callback: (args: {
        path: string;
    }) => Promise<{
        contents: string;
        loader: "js";
    }>): void;
}
export interface BunPlugin {
    name: string;
    setup(build: BunPluginBuilder): void;
}
/** Use it in a preload file: `plugin(await canoa())`. */
export default function canoa(): Promise<BunPlugin>;
