# JSON decode

The input is the decimal size `n`, from 0 through 1,000,000. The program writes the JSON text of `n` records (the text of `json-encode`, with a different digest) with a buffer, decodes it with `json.decode<Rec[]>` and folds the records into a hash. References: `JSON.parse` in TypeScript, `serde_json` in Rust, and a hand-written parser over the bytes (Swift) or the characters (Kotlin) whose fields may come in any order. The text is built the same way in every program, so the zero runs remove it.

No kotlinx.serialization jar is in the class path of the harness, and Swift `Codable` is not used (testing §12.1).

The time and memory budgets (testing §12.3) need a run on a qualified host.
