//! What the home agent's scripts reach besides the modules' toolsets: the
//! conversation's files behind the VFD classes ([`files`]), and the
//! objects `skills`, `memory`, `turn`, `web` and, while a task runner is
//! connected, `tasks`. Each is built for one member's turn; each method
//! takes one object (or nothing) and throws with the failure's text. The
//! namespace [`utils`] is the same for everyone.

pub mod files;
pub mod memory;
pub mod skills;
pub mod tasks;
pub mod turn;
pub mod utils;
pub mod web;

use ai_toolset::TypeSpec;
use automation_script::{HostError, MethodSpec};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// A method whose argument is `A` and whose result is `O`.
fn method<A: JsonSchema, O: JsonSchema>(
    name: &'static str,
    description: &'static str,
) -> MethodSpec {
    MethodSpec {
        input: Some(TypeSpec::input::<A>()),
        ..bare::<O>(name, description)
    }
}

/// A method that takes nothing and whose result is `O`.
fn bare<O: JsonSchema>(name: &'static str, description: &'static str) -> MethodSpec {
    MethodSpec {
        name,
        description,
        input: None,
        output: Some(TypeSpec::output::<O>()),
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

/// A method's result as the script sees it.
fn answer(result: impl Serialize) -> Result<Value, HostError> {
    serde_json::to_value(result).map_err(thrown)
}

/// A failure as the script sees it: its text.
fn thrown(error: impl std::fmt::Display) -> HostError {
    HostError::new(error.to_string())
}

/// A call of a method the object does not have.
fn no_such_method(method: &str) -> HostError {
    HostError::new(format!("no such method: {method}"))
}
