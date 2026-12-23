# create-canoa

Creates a project of [Canoa](https://github.com/canoalang/canoa), a statically typed language that compiles to
TypeScript, Rust, Swift and Kotlin source.

```sh
npm create canoa@latest my-app
npm create canoa@latest my-app -- --template web --ext cn
```

On a terminal it asks for the folder, the template (`web`, `api`, `swift`, `kotlin`, `library` or `workspace`) and the
extension of the source files (`cn` or `canoa`) that the arguments leave out. Then it runs `canoa new`.

## License

MIT or Apache License 2.0, at your option.
