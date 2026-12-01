use serde_json::{Value, json};

fn sanitize_schema(schema: Value) -> Value {
    match schema {
        Value::Object(mut map) => {

            for key in [
                "$schema",
                "$id",
                "$ref",
                "title",
                "examples",
                "default",
            ] {
                map.remove(key);
            }

            if let Some(props) = map.get_mut("properties").and_then(Value::as_object_mut) {
                let keys: Vec<String> = props.keys().cloned().collect();
                for k in keys {
                    if let Some(v) = props.remove(&k) {
                        props.insert(k, sanitize_schema(v));
                    }
                }
            }
            if let Some(items) = map.remove("items") {
                map.insert("items".into(), sanitize_schema(items));
            }
            Value::Object(map)
        }
        other => other,
    }
}

pub(super) fn translate_tools(tools: &[Value]) -> Vec<Value> {
    tools
        .iter()
        .filter_map(|t| {
            let name = t.get("name").and_then(Value::as_str)?;
            let description = t.get("description").and_then(Value::as_str).unwrap_or("");
            let parameters = t
                .get("input_schema")
                .cloned()
                .map(sanitize_schema)
                .unwrap_or_else(|| json!({ "type": "object", "properties": {} }));
            Some(json!({
                "type": "function",
                "function": {
                    "name": name,
                    "description": description,
                    "parameters": parameters,
                }
            }))
        })
        .collect()
}
