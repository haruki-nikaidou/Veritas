//! Namespaces: globals that hold classes and functions of the embedder,
//! for pure work on data the script already has.
//!
//! They run on the session's thread, while the script waits, so they are no
//! host calls: only the `FileVFD` a constructor reads is one. An instance is
//! an object of the script like any other: the constructor gives it the
//! parsed fields as own properties, and `toString` reads those back and
//! checks them. Nothing about it is kept on the Rust side.

use crate::convert::{self, Mode};
use crate::host::HostError;
use crate::memory::release;
use crate::session::{block_on, check_memory, files, free_memory, js_error, namespace};
use crate::vfd;
use ai_toolset::TypeSpec;
use boa_engine::object::{ConstructorBuilder, FunctionObjectBuilder, ObjectInitializer};
use boa_engine::property::Attribute;
use boa_engine::{
    Context, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, js_string,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt::Display;
use std::sync::Arc;

/// The name of the method every [`Class`] has.
pub(crate) const TO_STRING: &str = "toString";

/// How many bytes a file's fields may take in the script for each of its
/// own; a file is refused before it is read when they would not fit.
const BYTES_HELD_PER_BYTE: usize = 8;

type Parse = Arc<dyn Fn(&[u8]) -> Result<Value, HostError> + Send + Sync>;
type Write = Arc<dyn Fn(Value) -> Result<String, HostError> + Send + Sync>;
type Call = Arc<dyn Fn(Value) -> Result<Value, HostError> + Send + Sync>;

/// A global object that holds classes and functions, such as `utils`.
#[derive(Clone)]
pub struct Namespace {
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    pub(crate) classes: Vec<Class>,
    pub(crate) functions: Vec<Function>,
}

impl Namespace {
    /// The global `name`, without anything in it.
    pub const fn new(name: &'static str, description: &'static str) -> Self {
        Self {
            name,
            description,
            classes: Vec::new(),
            functions: Vec::new(),
        }
    }

    #[must_use]
    pub fn class(mut self, class: Class) -> Self {
        self.classes.push(class);
        self
    }

    #[must_use]
    pub fn function(mut self, function: Function) -> Self {
        self.functions.push(function);
        self
    }
}

/// A class over a file format: `new` parses a `FileVFD` or a string into
/// the instance's fields, and `toString` writes them.
#[derive(Clone)]
pub struct Class {
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    /// The instance's fields: the properties of a struct.
    pub(crate) fields: TypeSpec,
    pub(crate) functions: Vec<Function>,
    empty: Arc<dyn Fn() -> Result<Value, HostError> + Send + Sync>,
    parse: Parse,
    write: Write,
}

impl Class {
    /// The class `name`, whose instances have the fields of the struct `T`:
    /// those of `T::default()` without a source, else what `parse` reads
    /// from the source's bytes. `write` makes the text of `toString`.
    pub fn new<T, E>(
        name: &'static str,
        description: &'static str,
        parse: fn(&[u8]) -> Result<T, E>,
        write: fn(&T) -> Result<String, E>,
    ) -> Self
    where
        T: Default + Serialize + DeserializeOwned + JsonSchema + 'static,
        E: Display + 'static,
    {
        Self {
            name,
            description,
            fields: TypeSpec::input::<T>(),
            functions: Vec::new(),
            empty: Arc::new(|| to_value(&T::default())),
            parse: Arc::new(move |source| to_value(&parse(source).map_err(thrown)?)),
            write: Arc::new(move |fields| write(&from_value(fields)?).map_err(thrown)),
        }
    }

    /// A static method of the class.
    #[must_use]
    pub fn function(mut self, function: Function) -> Self {
        self.functions.push(function);
        self
    }
}

/// A function of a [`Namespace`], or a static method of a [`Class`].
#[derive(Clone)]
pub struct Function {
    pub(crate) name: &'static str,
    pub(crate) description: &'static str,
    /// The name of its one parameter.
    pub(crate) parameter: &'static str,
    pub(crate) input: TypeSpec,
    pub(crate) output: TypeSpec,
    call: Call,
}

impl Function {
    /// The function `name(parameter)`, which `call` computes.
    pub fn new<A, O>(
        name: &'static str,
        description: &'static str,
        parameter: &'static str,
        call: fn(A) -> Result<O, HostError>,
    ) -> Self
    where
        A: DeserializeOwned + JsonSchema + 'static,
        O: Serialize + JsonSchema + 'static,
    {
        Self {
            name,
            description,
            parameter,
            input: TypeSpec::input::<A>(),
            output: TypeSpec::output::<O>(),
            call: Arc::new(move |argument| {
                let argument = from_value(argument)
                    .map_err(|error| HostError::new(format!("{parameter}: {error}")))?;
                to_value(&call(argument)?)
            }),
        }
    }
}

fn thrown(error: impl Display) -> HostError {
    HostError::new(error.to_string())
}

fn to_value(value: &impl Serialize) -> Result<Value, HostError> {
    serde_json::to_value(value).map_err(thrown)
}

/// `value` as a `T`; the error names the field at fault, such as
/// `events[12].start_ms`.
fn from_value<T: DeserializeOwned>(value: Value) -> Result<T, HostError> {
    serde_path_to_error::deserialize(value).map_err(|error| {
        let path = error.path().to_string();
        let error = error.into_inner();
        HostError::new(if path == "." {
            error.to_string()
        } else {
            format!("{path}: {error}")
        })
    })
}

/// Register `namespace`, the `index`th of the session.
pub(crate) fn register(context: &mut Context, index: usize, namespace: &Namespace) -> JsResult<()> {
    let mut members: Vec<(&'static str, JsObject)> = Vec::new();
    for (class_index, class) in namespace.classes.iter().enumerate() {
        let mut builder = ConstructorBuilder::new(
            context,
            NativeFunction::from_copy_closure(move |target, args, context| {
                construct(index, class_index, target, args, context)
            }),
        );
        builder.name(class.name).method(
            NativeFunction::from_copy_closure(move |this, _, context| {
                to_string(index, class_index, this, context)
            }),
            js_string!(TO_STRING),
            0,
        );
        for (function_index, function) in class.functions.iter().enumerate() {
            let find = move |namespace: &Namespace| {
                let class = namespace.classes.get(class_index)?;
                class.functions.get(function_index).cloned()
            };
            builder.static_method(
                NativeFunction::from_copy_closure(move |_, args, context| {
                    call(index, find, args, context)
                }),
                JsString::from(function.name),
                1,
            );
        }
        members.push((class.name, builder.build().constructor()));
    }
    for (function_index, function) in namespace.functions.iter().enumerate() {
        let find = move |namespace: &Namespace| namespace.functions.get(function_index).cloned();
        let native = NativeFunction::from_copy_closure(move |_, args, context| {
            call(index, find, args, context)
        });
        let built = FunctionObjectBuilder::new(context.realm(), native)
            .name(function.name)
            .length(1)
            .build();
        members.push((function.name, built.into()));
    }
    let mut object = ObjectInitializer::new(context);
    for (name, member) in members {
        object.property(JsString::from(name), member, Attribute::all());
    }
    let object = object.build();
    context.register_global_property(JsString::from(namespace.name), object, Attribute::all())
}

fn type_error(message: impl Into<std::borrow::Cow<'static, str>>) -> boa_engine::JsError {
    JsNativeError::typ().with_message(message).into()
}

/// The `class`th class of the `index`th namespace.
fn class(index: usize, class: usize) -> JsResult<Class> {
    namespace(index)
        .and_then(|namespace| namespace.classes.get(class).cloned())
        .ok_or_else(|| js_error("no such class"))
}

/// `new Class(source)`; `target` is the constructor `new` was called on.
fn construct(
    index: usize,
    class_index: usize,
    target: &JsValue,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    check_memory()?;
    let class = class(index, class_index)?;
    let Some(target) = target.as_object().filter(JsObject::is_constructor) else {
        return Err(type_error(format!("{} is built with `new`", class.name)));
    };
    let fields = match args.first().filter(|source| !source.is_undefined()) {
        None => (class.empty)(),
        Some(source) => {
            if let Some(text) = source.as_string() {
                (class.parse)(text.to_std_string_lossy().as_bytes())
            } else if let Some((path, false)) =
                source.as_object().and_then(|object| vfd::of(&object))
            {
                let files = files()?;
                let max = free_memory() / BYTES_HELD_PER_BYTE;
                let max = u64::try_from(max).unwrap_or(u64::MAX);
                let bytes = block_on(|| files.read(&path, max))?;
                let fields = (class.parse)(&bytes);
                release(bytes);
                fields
            } else {
                return Err(type_error(format!(
                    "{} is built from a FileVFD or a string",
                    class.name
                )));
            }
        }
    };
    let fields = fields.map_err(|error| js_error(error.message))?;
    let instance = JsValue::from_json(&fields, context)?;
    let prototype = target.get(js_string!("prototype"), context)?.as_object();
    if let Some(object) = instance.as_object() {
        object.set_prototype(prototype);
    }
    Ok(instance)
}

/// `instance.toString()`: the text of the fields it has now.
fn to_string(
    index: usize,
    class_index: usize,
    this: &JsValue,
    context: &mut Context,
) -> JsResult<JsValue> {
    check_memory()?;
    let class = class(index, class_index)?;
    let fields = convert::to_json(this, Mode::Argument, context)?.unwrap_or(Value::Null);
    (class.write)(fields)
        .map(|text| JsString::from(text.as_str()).into())
        .map_err(|error| js_error(error.message))
}

/// Call the function `find` finds in the `index`th namespace.
fn call(
    index: usize,
    find: impl FnOnce(&Namespace) -> Option<Function>,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    check_memory()?;
    let function = namespace(index)
        .and_then(|namespace| find(&namespace))
        .ok_or_else(|| js_error("no such function"))?;
    let argument = match args.first() {
        Some(argument) => convert::to_json(argument, Mode::Argument, context)?,
        None => None,
    };
    let output = (function.call)(argument.unwrap_or(Value::Null))
        .map_err(|error| js_error(error.message))?;
    JsValue::from_json(&output, context)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{Globals, api_index};
    use crate::session::tests::{Disk, value};
    use crate::session::{Limits, ScriptSession};
    use serde::Deserialize;
    use serde_json::json;

    /// Rows of `name=count`.
    #[derive(Default, Serialize, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Sheet {
        /// The rows, in order.
        rows: Vec<Row>,
        warnings: Vec<String>,
    }

    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Row {
        name: String,
        /// How many.
        #[serde(default)]
        count: u32,
    }

    fn parse(source: &[u8]) -> Result<Sheet, String> {
        let text = std::str::from_utf8(source).map_err(|_| "not UTF-8")?;
        let mut sheet = Sheet::default();
        for line in text.lines() {
            match line.split_once('=') {
                Some((name, count)) => sheet.rows.push(Row {
                    name: name.to_owned(),
                    count: count.parse().map_err(|_| format!("no number: {count}"))?,
                }),
                None => sheet.warnings.push(line.to_owned()),
            }
        }
        Ok(sheet)
    }

    fn write(sheet: &Sheet) -> Result<String, String> {
        let mut text = String::new();
        for (index, row) in sheet.rows.iter().enumerate() {
            if row.name.contains('=') {
                return Err(format!("rows[{index}].name has a ="));
            }
            text.push_str(&format!("{}={}\n", row.name, row.count));
        }
        Ok(text)
    }

    fn tools() -> Namespace {
        Namespace::new("tools", "Quick work.")
            .class(
                Class::new("Sheet", "A sheet.", parse, write).function(Function::new(
                    "names",
                    "The names in `text`.",
                    "text",
                    |text: String| {
                        let sheet = parse(text.as_bytes()).map_err(HostError::new)?;
                        Ok(sheet
                            .rows
                            .into_iter()
                            .map(|row| row.name)
                            .collect::<Vec<_>>())
                    },
                )),
            )
            .function(Function::new(
                "half",
                "Half of `n`.",
                "n",
                |n: u32| match n % 2 {
                    0 => Ok(n / 2),
                    _ => Err(HostError::new("odd")),
                },
            ))
    }

    fn globals() -> Globals {
        let disk = Disk::default();
        disk.files().insert("/m/a.txt".into(), b"a=1\nb=2".to_vec());
        Globals {
            files: Some(Arc::new(disk)),
            namespaces: vec![Arc::new(tools())],
            ..Globals::default()
        }
    }

    fn session_with(limits: Limits) -> ScriptSession {
        ScriptSession::spawn(globals(), limits, tokio::runtime::Handle::current()).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_instance_is_built_from_a_file_a_string_or_nothing() {
        let session = session_with(Limits::default());
        assert_eq!(
            value(
                &session,
                "const all = [new tools.Sheet(new FileVFD('/m/a.txt')), new tools.Sheet('c=3\\nx'), \
                              new tools.Sheet(), new tools.Sheet(undefined)]; \
                 [all, all.every(s => s instanceof tools.Sheet), Object.keys(all[0]), \
                  all[0].constructor.name]"
            )
            .await,
            json!([
                [
                    { "rows": [{ "name": "a", "count": 1 }, { "name": "b", "count": 2 }], "warnings": [] },
                    { "rows": [{ "name": "c", "count": 3 }], "warnings": ["x"] },
                    { "rows": [], "warnings": [] },
                    { "rows": [], "warnings": [] },
                ],
                true,
                ["rows", "warnings"],
                "Sheet",
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn to_string_writes_the_fields_as_they_are_now() {
        let session = session_with(Limits::default());
        assert_eq!(
            value(
                &session,
                "const s = new tools.Sheet('a=2\\nb=4'); \
                 s.rows = s.rows.map(r => ({ ...r, name: r.name + '!' })); \
                 for (const row of s.rows) row.count = row.count * 1.5; \
                 s.rows.push({ name: 'c' }); \
                 [s.toString(), `${new tools.Sheet(s.toString())}` === String(s)]"
            )
            .await,
            json!(["a!=3\nb!=6\nc=0\n", true])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_is_refused_throws_with_its_place() {
        let session = session_with(Limits::default());
        assert_eq!(
            value(
                &session,
                "const edited = edit => () => { \
                     const s = new tools.Sheet('a=1\\nb=2'); edit(s); return s.toString() }; \
                 [edited(s => { s.rows[1].name = 'x=y' }), \
                  edited(s => { s.rows[1].count = 'many' }), \
                  edited(s => { s.rows[0].count = 0.5 }), \
                  edited(s => { delete s.rows[1].name }), \
                  edited(s => { s.row = [] }), \
                  edited(s => { s.rows[0].name = () => 1 }), \
                  () => new tools.Sheet('a=b'), \
                  () => new tools.Sheet(7), \
                  () => new tools.Sheet(new DirectoryVFD('/m')), \
                  () => new tools.Sheet(new FileVFD('/m/none')), \
                  () => tools.Sheet('a=1'), \
                  () => tools.half(3), \
                  () => tools.Sheet.names(), \
                 ].map(f => { try { return f() } catch (e) { return e.message } })"
            )
            .await,
            json!([
                "rows[1].name has a =",
                "rows[1].count: invalid type: string \"many\", expected u32",
                "rows[0].count: invalid type: floating point `0.5`, expected u32",
                "rows[1]: missing field `name`",
                "row: unknown field `row`, expected `rows` or `warnings`",
                "a function cannot be passed to a host call",
                "no number: b",
                "Sheet is built from a FileVFD or a string",
                "Sheet is built from a FileVFD or a string",
                "no such file",
                "Sheet is built with `new`",
                "odd",
                "text: invalid type: null, expected a string",
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn functions_are_called_on_the_namespace_and_on_the_class() {
        let session = session_with(Limits::default());
        assert_eq!(
            value(&session, "[tools.half(8), tools.Sheet.names('a=1')]").await,
            json!([4, ["a"]])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_reading_a_file_is_a_host_call() {
        let session = session_with(Limits {
            host_calls_per_eval: 1,
            ..Limits::default()
        });
        assert_eq!(
            value(
                &session,
                "for (let i = 0; i < 5; i++) new tools.Sheet(new tools.Sheet('a=1').toString()); \
                 const file = new FileVFD('/m/a.txt'); \
                 const read = new tools.Sheet(file).rows.length; \
                 try { new tools.Sheet(file) } catch (e) { [read, e.message] }"
            )
            .await,
            json!([2, "too many host calls"])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_namespace_is_described_at_each_level() {
        let session = session_with(Limits::default());
        let rows = "    /** The rows, in order. */\n    rows: Row[];\n";
        let names = "    /** The names in `text`. */\n    static names(text: string): string[];\n";
        let half = "  /** Half of `n`. */\n  function half(n: integer): integer;\n";
        let row = "\ninterface Row {\n  /** How many. Default 0. */\n  count?: integer;\n  \
                   name: string;\n}\n";
        let described = value(&session, "describe('tools')").await;
        let described = described.as_str().unwrap();
        assert!(
            described.starts_with("/** Quick work. */\ndeclare namespace tools {\n  /** A sheet. */\n  class Sheet {\n"),
            "{described}"
        );
        for part in [
            "    constructor(source?: FileVFD | string);\n",
            rows,
            "    warnings: string[];\n",
            "    toString(): string;\n",
            names,
            half,
        ] {
            assert!(described.contains(part), "{part}\n{described}");
        }
        assert!(described.ends_with(row), "{described}");

        let class = value(&session, "describe('tools.Sheet')").await;
        let class = class.as_str().unwrap();
        assert!(class.contains(rows) && class.contains(names), "{class}");
        assert!(!class.contains("half"), "{class}");

        assert_eq!(
            value(&session, "describe('tools.Sheet.rows')").await,
            json!(format!(
                "declare namespace tools {{\n  class Sheet {{\n{rows}  }}\n}}\n{row}"
            ))
        );
        assert_eq!(
            value(&session, "describe('tools.Sheet.rows', 0)").await,
            json!(format!(
                "declare namespace tools {{\n  class Sheet {{\n{rows}  }}\n}}\n\n\
                 // Not declared: Row. describe(\"tools.Sheet.rows\", 1) declares them.\n"
            ))
        );
        assert_eq!(
            value(&session, "describe('tools.half')").await,
            json!(format!("declare namespace tools {{\n{half}}}\n"))
        );
        assert_eq!(
            value(
                &session,
                "['tools.nope', 'tools.Sheet.nope', 'tools.half.n', 'tools.Sheet.rows.name'] \
                 .map(name => { try { return describe(name) } catch (e) { return e.message } })"
            )
            .await,
            json!([
                "nothing is named `tools.nope`",
                "nothing is named `tools.Sheet.nope`",
                "nothing is named `tools.half.n`",
                "nothing is named `tools.Sheet.rows.name`",
            ])
        );
    }

    #[test]
    fn the_index_has_a_namespaces_signatures_alone() {
        let index = api_index(&Globals {
            files: None,
            ..globals()
        });
        assert_eq!(
            index,
            "/** Quick work. */\ndeclare namespace tools {\n  /** A sheet. */\n  class Sheet {\n    \
             constructor(source?: string);\n    rows: Row[];\n    warnings: string[];\n    \
             toString(): string;\n    static names(text: string): string[];\n  }\n  \
             function half(n: integer): integer;\n}\n"
        );
    }
}
