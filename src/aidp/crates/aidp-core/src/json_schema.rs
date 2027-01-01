//! Draft 7 validation against the schemas embedded in the binary.

use crate::models::enums::schema_compile_error::SchemaCompileError;
use serde_json::Value;

/// A schema compiled once, reporting each violation as `path: message`.
pub struct CompiledSchema(jsonschema::JSONSchema);

impl CompiledSchema {
    /// Compiles `text`, dropping a relative `$id`: the validator cannot resolve it without a base.
    pub fn draft7(text: &str) -> Result<Self, SchemaCompileError> {
        let mut schema: Value = serde_json::from_str(text)?;
        if let Some(object) = schema.as_object_mut() {
            let relative_id = object
                .get("$id")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.contains("://"));
            if relative_id {
                object.remove("$id");
            }
        }
        let compiled = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .map(Self)
            .map_err(|error| SchemaCompileError::Compile(error.to_string()));
        compiled
    }

    pub fn violations(&self, instance: &Value) -> Result<(), Vec<String>> {
        self.0.validate(instance).map_err(|errors| {
            errors
                .map(|error| format!("{}: {}", error.instance_path, error))
                .collect()
        })
    }
}
