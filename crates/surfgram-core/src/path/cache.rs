use serde_json::Value;
use std::collections::HashMap;

pub(crate) struct PathCache {
    entries: HashMap<String, Value>,
}

impl PathCache {
    pub(crate) fn build(value: &Value) -> Self {
        let mut entries = HashMap::new();
        collect(value, "", &mut entries);
        Self { entries }
    }

    pub(crate) fn get_exact(&self, event: &str) -> Option<&Value> {
        self.entries.get(&event.to_ascii_lowercase())
    }
}

fn collect(value: &Value, prefix: &str, entries: &mut HashMap<String, Value>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.to_ascii_lowercase()
                } else {
                    format!("{}.{}", prefix, key.to_ascii_lowercase())
                };
                entries.insert(path.clone(), child.clone());
                collect(child, &path, entries);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                collect(child, &format!("{}[{}]", prefix, i), entries);
            }
        }
        _ => {}
    }
}
