use serde::de::DeserializeOwned;
use serde_json::Value;

/// A typed view of a JSON object sent from outside; anything but an object reads as empty.
pub trait ObjectView: Default + DeserializeOwned {
    fn of(value: &Value) -> Self {
        if !value.is_object() {
            return Self::default();
        }
        Self::deserialize(value).unwrap_or_default()
    }
}
