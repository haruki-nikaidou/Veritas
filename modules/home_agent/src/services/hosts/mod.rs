//! What the home agent's scripts reach besides the modules' toolsets: the
//! conversation's files behind the VFD classes ([`files`]), and the
//! objects `skills`, `memory`, `web` and, while a task runner is
//! connected, `tasks`. Each is built for one member's turn; each method
//! takes one object (or nothing) and throws with the failure's text.

pub mod files;
pub mod memory;
pub mod skills;
pub mod tasks;
pub mod web;

use agent_fs::Entry;
use automation_script::{HostError, MethodSpec};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// A method whose argument is `A`.
fn method<A: JsonSchema>(name: &'static str, description: &'static str) -> MethodSpec {
    MethodSpec {
        name,
        description,
        params: Some(schemars::schema_for!(A).to_value()),
    }
}

/// A method that takes nothing.
const fn bare(name: &'static str, description: &'static str) -> MethodSpec {
    MethodSpec {
        name,
        description,
        params: None,
    }
}

/// A call's first argument as `A`; no argument reads as `{}`.
fn args<A: DeserializeOwned>(args: Vec<Value>) -> Result<A, HostError> {
    let argument = match args.into_iter().next() {
        None | Some(Value::Null) => json!({}),
        Some(argument) => argument,
    };
    serde_json::from_value(argument)
        .map_err(|error| HostError::new(format!("invalid argument: {error}")))
}

/// A failure as the script sees it: its text.
fn thrown(error: impl std::fmt::Display) -> HostError {
    HostError::new(error.to_string())
}

/// `entry` as a script sees it.
fn entry(entry: Entry) -> Value {
    json!({
        "path": entry.path,
        "size_bytes": entry.size_bytes,
        "modified": base::ai::rfc3339(entry.modified),
    })
}

/// A call of a method the object does not have.
fn no_such_method(method: &str) -> HostError {
    HostError::new(format!("no such method: {method}"))
}
