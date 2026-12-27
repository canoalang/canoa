//! The one module that imports `serde_json` (TOOL4).

pub(crate) use serde_json::Value;

pub(crate) type Object = serde_json::Map<String, Value>;

pub(crate) fn object(text: &str) -> Result<Object, String> {
    match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) => Err("it is no JSON object".into()),
        Err(error) => Err(error.to_string()),
    }
}

/// JSON with a comma after the last item, the form of `bun.lock`.
pub(crate) fn relaxed(text: &str) -> Result<Object, String> {
    let mut out = String::with_capacity(text.len());
    let mut in_text = false;
    let mut escaped = false;
    // The place of a comma that has only space after it so far.
    let mut comma = None;
    for c in text.chars() {
        if in_text {
            in_text = escaped || c != '"';
            escaped = c == '\\' && !escaped;
        } else if c == ',' {
            comma = Some(out.len());
        } else if !c.is_whitespace() {
            if let (Some(at), ']' | '}') = (comma, c) {
                out.remove(at);
            }
            comma = None;
            in_text = c == '"';
        }
        out.push(c);
    }
    object(&out)
}

pub(crate) fn string<'a>(object: &'a Object, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

/// The words of a list, or the one word that stands in its place.
pub(crate) fn words<'a>(object: &'a Object, key: &str) -> Vec<&'a str> {
    match object.get(key) {
        Some(Value::String(word)) => vec![word],
        Some(Value::Array(words)) => words.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The entries of an object whose values are texts.
pub(crate) fn texts<'a>(object: &'a Object, key: &str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let entries = object.get(key).and_then(Value::as_object);
    entries
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.as_str(), value.as_str()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comma_after_the_last_item_is_left_out() {
        let read = relaxed("{ \"a,]\": [1, 2, ], \"b\\\",}\": { \"c\": \",}\", },\n}").unwrap();
        assert_eq!(
            Value::Object(read).to_string(),
            r#"{"a,]":[1,2],"b\",}":{"c":",}"}}"#
        );
    }
}
