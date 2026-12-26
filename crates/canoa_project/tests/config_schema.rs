//! The JSON Schema of `canoa.json` that the VS Code extension ships is the one of `cli-and-projects.md`, section 5.5, and
//! has the keys, the required keys and the closed lists of the reader (`editors-and-lsp.md`, section 6.8).
use canoa_project::Workspace;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;

const SCHEMA: &str = include_str!("../../../editors/vscode/schemas/canoa.schema.json");
const CHAPTER: &str = include_str!("../../../spec/toolchain/cli-and-projects.md");

/// The words between backticks after `start` in the message of `code` that has `about`.
fn listed(config: &Value, code: &str, about: &str, start: &str) -> BTreeSet<String> {
    let mut workspace = Workspace::new(1);
    workspace.set_text("canoa.json", Arc::from(config.to_string()));
    let snapshot = workspace.snapshot();
    let mut messages = (snapshot.project_diagnostics().into_iter())
        .map(|(_, error)| error)
        .filter(|error| error.code.to_string() == code && error.message.contains(about))
        .map(|error| error.message.split_once(start).expect(start).1.to_owned());
    let list = messages
        .next()
        .unwrap_or_else(|| panic!("no {code} for {about} in {config}"));
    let list = list.split(", and ").next().unwrap_or(&list);
    list.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn keys(schema: &Value) -> BTreeSet<String> {
    assert_eq!(schema["additionalProperties"], false);
    let keys = schema["properties"].as_object().unwrap().keys();
    keys.cloned().collect()
}

#[test]
fn the_schema_of_the_editor_is_the_reader_of_canoa_json() {
    let (_, section) = CHAPTER.split_once("### 5.5 The JSON Schema").unwrap();
    let block = section.split("```json\n").nth(1).unwrap();
    assert_eq!(SCHEMA, block.split("```").next().unwrap());

    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let unknown = |config: Value| listed(&config, "CN5003", "has no key `zz`", "Its keys are ");
    assert_eq!(keys(&schema), unknown(json!({"zz":1})));
    let targets = &schema["properties"]["targets"];
    assert_eq!(keys(targets), unknown(json!({"targets":{"zz":1}})));
    for (name, target) in targets["properties"].as_object().unwrap() {
        assert_eq!(keys(target), unknown(json!({"targets":{name:{"zz":1}}})));
        // Each required key is missed, and no other key is.
        let mut workspace = Workspace::new(1);
        let empty = json!({"targets":{name:{}}}).to_string();
        workspace.set_text("canoa.json", Arc::from(empty));
        let snapshot = workspace.snapshot();
        let missed: BTreeSet<_> = (snapshot.project_diagnostics().into_iter())
            .map(|(_, error)| error)
            .filter(|error| error.code.to_string() == "CN5005")
            .map(|error| error.message.split('`').nth(3).unwrap().to_owned())
            .collect();
        let required = target["required"].as_array().into_iter().flatten();
        let required: BTreeSet<_> = required
            .map(|key| key.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(required, missed, "{name}");
        for (key, value) in target["properties"].as_object().unwrap() {
            if let Some(values) = value["enum"].as_array() {
                let values: BTreeSet<_> = (values.iter())
                    .map(|value| value.as_str().unwrap().to_owned())
                    .collect();
                let config = json!({"targets":{name:{key:"zz"}}});
                let about = format!("`{key}` takes one of");
                assert_eq!(values, listed(&config, "CN5004", &about, "one of "));
            }
        }
    }
}
