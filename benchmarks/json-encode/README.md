# JSON encode

The input is the decimal size `n`, from 0 through 1,000,000. `n` records (`id`, `name`, `score`, `active`, `tags`) are built, then encoded as one JSON array with `json.encode`. One name in ten holds quotes. The digest is the length of the text and its first 100 characters. References: `JSON.stringify` in TypeScript, `serde_json` in Rust, a direct writer into a byte buffer in Swift, and a direct writer into a `StringBuilder` in Kotlin.

No kotlinx.serialization jar is in the class path of the harness (stdlib and coroutines only), so the Kotlin reference writes the text by hand.

The time and memory budgets (testing §12.3) need a run on a qualified host.
