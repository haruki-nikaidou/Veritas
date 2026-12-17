//! What a model is told about an operation.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use serde_json::{Map, Value};
use std::sync::Arc;

/// A JSON Schema (2020-12), shared by every transport that sends it.
pub type Schema = Arc<Map<String, Value>>;

/// What an operation does to what it acts on. Transports pass it on as a
/// hint; it protects nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Changes nothing.
    Read,
    /// Adds something; calling it again adds again.
    Create,
    /// Sets something; calling it again with the same argument changes
    /// nothing more.
    Update,
    /// Removes or invalidates something for good.
    Destroy,
}

/// One operation of a [`Toolset`](crate::Toolset).
#[derive(Debug, Clone)]
pub struct OpSpec {
    /// Its name within the toolset: lowercase words joined by `_`, so it is
    /// a JavaScript identifier and part of an MCP tool name.
    pub name: &'static str,
    /// What it does, for the model.
    pub description: &'static str,
    pub effect: Effect,
    /// The schema of its single argument, an object; `None`: it takes none.
    pub input: Option<Schema>,
    /// The schema of its result; `None`: any JSON.
    pub output: Option<Schema>,
}

impl OpSpec {
    /// An operation without an argument, whose result is any JSON.
    pub const fn new(name: &'static str, description: &'static str, effect: Effect) -> Self {
        Self {
            name,
            description,
            effect,
            input: None,
            output: None,
        }
    }

    /// It takes one argument: a `T`, which is a struct.
    #[must_use]
    pub fn input<T: JsonSchema>(mut self) -> Self {
        self.input = Some(schema::<T>(SchemaSettings::draft2020_12()));
        self
    }

    /// Its result is a `T`.
    #[must_use]
    pub fn output<T: JsonSchema>(mut self) -> Self {
        self.output = Some(schema::<T>(SchemaSettings::draft2020_12().for_serialize()));
        self
    }
}

/// The schema of `T` without what a model does not need at its root: the
/// dialect, and the type's own name and doc comment (the operation's
/// description says what it is).
fn schema<T: JsonSchema>(settings: SchemaSettings) -> Schema {
    let schema = settings.into_generator().into_root_schema_for::<T>();
    let mut object = match schema.to_value() {
        Value::Object(object) => object,
        _ => Map::new(),
    };
    for noise in ["$schema", "title", "description"] {
        object.remove(noise);
    }
    Arc::new(object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    /// A type's own doc comment.
    #[derive(Deserialize, Serialize, JsonSchema)]
    struct Args {
        /// A field's doc comment.
        name: String,
        #[serde(default)]
        tags: Vec<String>,
    }

    #[test]
    fn a_schema_keeps_its_fields_and_drops_the_root_noise() {
        let spec = OpSpec::new("add", "Add.", Effect::Create).input::<Args>();
        let input = spec.input.unwrap();
        assert_eq!(input["type"], "object");
        assert_eq!(
            input["properties"]["name"]["description"],
            "A field's doc comment."
        );
        assert!(
            ["$schema", "title", "description"]
                .iter()
                .all(|noise| !input.contains_key(*noise))
        );
    }

    #[test]
    fn an_input_may_omit_a_defaulted_field_an_output_always_has() {
        let spec = OpSpec::new("add", "Add.", Effect::Create)
            .input::<Args>()
            .output::<Args>();
        let required = |schema: &Schema| schema["required"].as_array().unwrap().len();
        assert_eq!(required(&spec.input.unwrap()), 1);
        assert_eq!(required(&spec.output.unwrap()), 2);
    }
}
