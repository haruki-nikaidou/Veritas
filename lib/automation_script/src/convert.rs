//! Script values as JSON: what a host call is handed, and what an input
//! prints, logs and echoes.
//!
//! boa's own `JsValue::to_json` copies own properties only and ignores
//! `toJSON`, so a VFD would arrive as `{}`. This walker follows
//! `JSON.stringify` (`toJSON`, enumerable own string keys, `undefined`
//! left out of objects and `null` in arrays) and knows the runtime's own
//! objects. A Promise is no value in either direction: it is refused, so
//! a call that was not awaited is told apart from its answer.

use crate::session::{can_send, send};
use crate::vfd;
use ai_toolset::VFD_KEY;
use boa_engine::builtins::promise::Promise;
use boa_engine::object::builtins::{JsArray, JsUint8Array};
use boa_engine::{Context, JsNativeError, JsObject, JsResult, JsValue, JsVariant, js_string};
use serde_json::{Map, Value, json};

/// What the JSON is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A host call's argument: a VFD becomes `{"$vfd": …}`, as the file
    /// system sends it, a `Uint8Array` its bytes as numbers; a function or
    /// an object of the script's own with the key `$vfd` is refused.
    Argument,
    /// What the model reads: a VFD is `{path, kind, canSend}`, a
    /// `Uint8Array` `"<N bytes>"`, and a function is left out.
    Output,
}

/// How deep a value may nest.
const MAX_DEPTH: usize = 128;
/// How many values one conversion may make, bytes of a `Uint8Array`
/// included.
const MAX_VALUES: usize = 1_000_000;

struct Walk {
    mode: Mode,
    /// The objects being converted, to refuse a cycle.
    open: Vec<JsObject>,
    /// What [`MAX_VALUES`] has left.
    left: usize,
}

/// `value` as JSON; `None` for what JSON leaves out (`undefined`, a symbol,
/// a function in [`Mode::Output`]).
pub(crate) fn to_json(
    value: &JsValue,
    mode: Mode,
    context: &mut Context,
) -> JsResult<Option<Value>> {
    let mut walk = Walk {
        mode,
        open: Vec::new(),
        left: MAX_VALUES,
    };
    walk.value(value, 0, context)
}

/// A VFD as the model reads it.
pub(crate) fn shown(path: &str, directory: bool) -> Value {
    json!({
        "path": path,
        "kind": if directory { "directory" } else { "file" },
        "canSend": can_send(path),
    })
}

/// `number` as `JSON.stringify` writes it: whole numbers without a
/// fraction, however the script computed them.
fn float(number: f64) -> Value {
    /// The largest number up to which every whole one is exact.
    const MAX_SAFE: f64 = 9_007_199_254_740_991.0;
    if number.fract() == 0.0 && number.abs() <= MAX_SAFE {
        Value::from(number as i64)
    } else {
        Value::from(number)
    }
}

fn type_error(message: &'static str) -> boa_engine::JsError {
    JsNativeError::typ().with_message(message).into()
}

impl Walk {
    fn spend(&mut self, values: usize) -> JsResult<()> {
        self.left = self
            .left
            .checked_sub(values)
            .ok_or_else(|| JsNativeError::range().with_message("the value is too large"))?;
        Ok(())
    }

    fn value(
        &mut self,
        value: &JsValue,
        depth: usize,
        context: &mut Context,
    ) -> JsResult<Option<Value>> {
        self.spend(1)?;
        Ok(match value.variant() {
            JsVariant::Null => Some(Value::Null),
            JsVariant::Undefined | JsVariant::Symbol(_) => None,
            JsVariant::Boolean(boolean) => Some(Value::Bool(boolean)),
            JsVariant::String(string) => Some(Value::String(string.to_std_string_escaped())),
            JsVariant::Float64(number) => Some(float(number)),
            JsVariant::Integer32(number) => Some(Value::from(number)),
            JsVariant::BigInt(_) => return Err(type_error("a BigInt is not JSON")),
            JsVariant::Object(object) => self.object(&object, depth, context)?,
        })
    }

    fn object(
        &mut self,
        object: &JsObject,
        depth: usize,
        context: &mut Context,
    ) -> JsResult<Option<Value>> {
        if let Some((path, directory)) = vfd::of(object) {
            return Ok(Some(match self.mode {
                Mode::Argument => {
                    let mut sent = Map::new();
                    sent.insert(VFD_KEY.to_owned(), send(&path, directory)?);
                    Value::Object(sent)
                }
                Mode::Output => shown(&path, directory),
            }));
        }
        if let Ok(array) = JsUint8Array::from_object(object.clone()) {
            let length = array.length(context)?;
            return Ok(Some(match self.mode {
                Mode::Argument => {
                    self.spend(length)?;
                    Value::Array(array.iter(context).map(Value::from).collect())
                }
                Mode::Output => Value::String(format!("<{length} bytes>")),
            }));
        }
        // A call that was not awaited: its answer is not there yet.
        if object.is::<Promise>() {
            return Err(type_error(match self.mode {
                Mode::Argument => "a Promise cannot be passed to a host call: await it first",
                Mode::Output => "a Promise is not a value: await it first",
            }));
        }
        if object.is_callable() {
            return match self.mode {
                Mode::Argument => Err(type_error("a function cannot be passed to a host call")),
                Mode::Output => Ok(None),
            };
        }
        if depth >= MAX_DEPTH {
            return Err(JsNativeError::range()
                .with_message("the value nests too deeply")
                .into());
        }
        if self.open.contains(object) {
            return Err(type_error("cyclic object value"));
        }
        let to_json = object.get(js_string!("toJSON"), context)?;
        if let Some(to_json) = to_json.as_callable() {
            let replaced = to_json.call(&object.clone().into(), &[], context)?;
            return self.value(&replaced, depth.saturating_add(1), context);
        }
        self.open.push(object.clone());
        let converted = if object.is_array() {
            self.array(object, depth, context)
        } else {
            self.fields(object, depth, context)
        };
        self.open.pop();
        converted.map(Some)
    }

    fn array(&mut self, object: &JsObject, depth: usize, context: &mut Context) -> JsResult<Value> {
        let length = object
            .get(js_string!("length"), context)?
            .to_length(context)?;
        let mut items = Vec::new();
        for index in 0..length {
            let item = object.get(index, context)?;
            items.push(
                self.value(&item, depth.saturating_add(1), context)?
                    .unwrap_or(Value::Null),
            );
        }
        Ok(Value::Array(items))
    }

    fn fields(
        &mut self,
        object: &JsObject,
        depth: usize,
        context: &mut Context,
    ) -> JsResult<Value> {
        // `Object.keys`: the enumerable own string keys, read once, so what
        // is converted is exactly what was checked.
        let keys = context
            .intrinsics()
            .constructors()
            .object()
            .constructor()
            .get(js_string!("keys"), context)?;
        let keys = keys
            .as_callable()
            .ok_or_else(|| type_error("Object.keys is gone"))?
            .call(&JsValue::undefined(), &[object.clone().into()], context)?;
        let keys = keys
            .as_object()
            .ok_or_else(|| type_error("Object.keys answered no array"))
            .and_then(|keys| JsArray::from_object(keys.clone()))?;
        let mut fields = Map::new();
        for index in 0..keys.length(context)? {
            let key = keys.get(index, context)?.to_string(context)?;
            let name = key.to_std_string_escaped();
            if self.mode == Mode::Argument && name == VFD_KEY {
                return Err(type_error("`$vfd` is reserved for VFDs"));
            }
            let field = object.get(key, context)?;
            if let Some(field) = self.value(&field, depth.saturating_add(1), context)? {
                fields.insert(name, field);
            }
        }
        Ok(Value::Object(fields))
    }
}
