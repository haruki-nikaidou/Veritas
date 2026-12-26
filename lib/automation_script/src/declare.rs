//! What a script can call as TypeScript declarations, in the style of a
//! `.d.ts` file: what `describe` answers and the index lists.
//!
//! The types come from the schemas of [`TypeSpec`]s. A signature names its
//! types; how many levels of the named types are declared below it is the
//! reader's choice, so a large type costs only what is asked for.

use crate::files::{ClassSpec, FunctionSpec};
use crate::host::MethodSpec;
use crate::namespace::{Class, Function, Namespace, TO_STRING};
use ai_toolset::{TypeSpec, VFD_KEYWORD};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

type Node = Map<String, Value>;

/// A member of an object, a class or a union: its comment and its text.
type Member = (Option<String>, String);

/// What describes a type without being part of it, and the definitions
/// beside it.
const NOT_BODY: [&str; 4] = ["$schema", "$defs", "title", "description"];

/// A type as its schema `node`, inside the schema `root` whose definitions
/// it refers to. `own` is the name of `root`'s type, if it has one.
#[derive(Clone, Copy)]
struct Type<'a> {
    node: &'a Node,
    root: &'a Node,
    own: Option<&'a str>,
}

impl<'a> Type<'a> {
    fn of(spec: &'a TypeSpec) -> Self {
        Self {
            node: &spec.schema,
            root: &spec.schema,
            own: spec.name.as_deref(),
        }
    }

    /// The type `node` within this one; `None` for a schema that says
    /// nothing (`true`).
    fn inner(self, node: &'a Value) -> Option<Self> {
        node.as_object().map(|node| Self { node, ..self })
    }

    /// The named type `$ref` leads to.
    fn target(self, node: &'a Node) -> Option<(&'a str, Self)> {
        let reference = node.get("$ref")?.as_str()?;
        if reference == "#" {
            return Some((
                self.own?,
                Self {
                    node: self.root,
                    ..self
                },
            ));
        }
        let name = reference.strip_prefix("#/$defs/")?;
        let definition = self.root.get("$defs")?.get(name)?;
        Some((name, self.inner(definition)?))
    }

    fn body(self) -> impl Iterator<Item = (&'a String, &'a Value)> {
        self.node
            .iter()
            .filter(|(key, _)| !NOT_BODY.contains(&key.as_str()))
    }

    /// Every named type this one is made of, however deep.
    fn parts(self) -> BTreeMap<&'a str, &'a Node> {
        let mut parts = BTreeMap::new();
        let mut open: Vec<&'a Value> = self.body().map(|(_, value)| value).collect();
        while let Some(value) = open.pop() {
            match value {
                Value::Object(node) => {
                    if let Some((name, target)) = self.target(node)
                        && parts.insert(name, target.node).is_none()
                    {
                        open.extend(target.node.values());
                    }
                    open.extend(node.values());
                }
                Value::Array(values) => open.extend(values),
                _ => {}
            }
        }
        parts
    }

    /// Whether both are the same type, whichever schemas they are in.
    fn same(self, other: Type<'_>) -> bool {
        self.body().eq(other.body()) && self.parts() == other.parts()
    }
}

/// A type the declarations name.
struct Named<'a> {
    /// Its name in the declarations: `base`, numbered when another type has
    /// that name.
    name: String,
    base: &'a str,
    ty: Type<'a>,
    /// How many types lead to it from a signature, itself included.
    level: usize,
}

/// The types a declaration names, in the order it names them, so that
/// their levels never fall.
#[derive(Default)]
struct Types<'a>(Vec<Named<'a>>);

impl<'a> Types<'a> {
    fn name(&mut self, base: &'a str, ty: Type<'a>, level: usize) -> String {
        let mut others = 0_usize;
        for known in self.0.iter().filter(|known| known.base == base) {
            if known.ty.same(ty) {
                return known.name.clone();
            }
            others = others.saturating_add(1);
        }
        let name = match others {
            0 => base.to_owned(),
            _ => format!("{base}{}", others.saturating_add(1)),
        };
        self.0.push(Named {
            name: name.clone(),
            base,
            ty,
            level,
        });
        name
    }

    /// `spec` as a signature writes it.
    fn spec(&mut self, spec: &'a TypeSpec) -> String {
        match &spec.name {
            Some(name) => self.name(name, Type::of(spec), 1),
            None => self.text(Type::of(spec), 1, 1),
        }
    }

    /// `ty` as an expression whose lines after the first are indented by
    /// `indent`. The types it names are at `level`.
    fn text(&mut self, ty: Type<'a>, level: usize, indent: usize) -> String {
        let node = ty.node;
        let list = |key: &str| node.get(key).and_then(Value::as_array);
        if let Some(classes) = list(VFD_KEYWORD) {
            return union(classes.iter().filter_map(Value::as_str));
        }
        if let Some((name, target)) = ty.target(node) {
            return self.name(name, target, level);
        }
        if let Some(value) = node.get("const") {
            return value.to_string();
        }
        if let Some(values) = list("enum") {
            return union(values.iter().map(Value::to_string));
        }
        if let Some(variants) = list("oneOf").or_else(|| list("anyOf")) {
            return self.variants(ty, variants, level, indent);
        }
        match node.get("type") {
            Some(Value::String(kind)) => self.kind(ty, kind, level, indent),
            Some(Value::Array(kinds)) => union(
                kinds
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|kind| self.kind(ty, kind, level, indent)),
            ),
            _ => "unknown".to_owned(),
        }
    }

    fn variants(
        &mut self,
        ty: Type<'a>,
        variants: &'a [Value],
        level: usize,
        indent: usize,
    ) -> String {
        let inner = indent.saturating_add(1);
        let members: Vec<Member> = variants
            .iter()
            .filter_map(|variant| ty.inner(variant))
            .map(|variant| {
                (
                    comment(variant.node, None),
                    self.text(variant, level, inner),
                )
            })
            .collect();
        if members.iter().all(|(comment, _)| comment.is_none()) {
            return union(members.into_iter().map(|(_, text)| text));
        }
        let pad = "  ".repeat(inner);
        members
            .into_iter()
            .map(|(comment, text)| match comment {
                Some(comment) => format!("\n{pad}{comment}\n{pad}| {text}"),
                None => format!("\n{pad}| {text}"),
            })
            .collect()
    }

    /// `ty` when it is of the JSON type `kind`.
    fn kind(&mut self, ty: Type<'a>, kind: &str, level: usize, indent: usize) -> String {
        match kind {
            "array" => {
                let item = self.nested(ty, "items", level, indent);
                if item.contains('|') {
                    format!("Array<{item}>")
                } else {
                    format!("{item}[]")
                }
            }
            "object" if ty.node.contains_key("properties") => {
                let members = self.properties(ty, |_| true, level, indent);
                let plain = members
                    .iter()
                    .all(|(comment, text)| comment.is_none() && !text.contains('\n'));
                if plain {
                    let texts: Vec<String> = members.into_iter().map(|(_, text)| text).collect();
                    format!("{{ {} }}", texts.join("; "))
                } else {
                    block(&members, indent)
                }
            }
            "object" => match ty.node.get("additionalProperties") {
                None | Some(Value::Bool(false)) => "{}".to_owned(),
                Some(_) => {
                    let value = self.nested(ty, "additionalProperties", level, indent);
                    format!("Record<string, {value}>")
                }
            },
            // `string`, `number`, `boolean` and `null` as they are, and
            // `integer`, which TypeScript has no name for.
            other => other.to_owned(),
        }
    }

    /// The type under `key` of `ty`.
    fn nested(&mut self, ty: Type<'a>, key: &str, level: usize, indent: usize) -> String {
        match ty.node.get(key).and_then(|node| ty.inner(node)) {
            Some(inner) => self.text(inner, level, indent),
            None => "unknown".to_owned(),
        }
    }

    /// The properties of the object `ty` that `wanted` names.
    fn properties(
        &mut self,
        ty: Type<'a>,
        wanted: impl Fn(&str) -> bool,
        level: usize,
        indent: usize,
    ) -> Vec<Member> {
        let Some(properties) = ty.node.get("properties").and_then(Value::as_object) else {
            return Vec::new();
        };
        let required = required(ty.node);
        properties
            .iter()
            .filter(|(name, _)| wanted(name))
            .map(|(name, node)| {
                let optional = if required.iter().any(|required| required == name) {
                    ""
                } else {
                    "?"
                };
                let head = format!("{}{optional}:", key(name));
                match ty.inner(node) {
                    Some(inner) => (
                        comment(
                            inner.node,
                            inner.node.get("default").filter(|_| !optional.is_empty()),
                        ),
                        after(&head, &self.text(inner, level, indent.saturating_add(1))),
                    ),
                    None => (None, after(&head, "unknown")),
                }
            })
            .collect()
    }

    /// The call of `method`, `add(input: AddArgs): Promise<Added>`: a host
    /// call answers a Promise.
    fn signature(&mut self, method: &'a MethodSpec) -> String {
        let input = method.input.as_ref().map_or_else(String::new, |input| {
            let optional = if required(&input.schema).is_empty() {
                "?"
            } else {
                ""
            };
            format!("input{optional}: {}", self.spec(input))
        });
        let output = match &method.output {
            Some(output) => self.spec(output),
            None => "unknown".to_owned(),
        };
        format!("{}({input}): Promise<{output}>", method.name)
    }

    /// The call of `function`, `parseText(text: string): Token[]`.
    fn function(&mut self, function: &'a Function) -> String {
        let input = self.spec(&function.input);
        let output = self.spec(&function.output);
        format!(
            "{}({}: {input}): {output}",
            function.name, function.parameter
        )
    }

    /// The declarations of the named types within `depth` levels, each
    /// after a blank line, and the names of the next level's types.
    fn declare(&mut self, depth: usize) -> (String, Vec<&str>) {
        let mut out = String::new();
        let mut next = 0_usize;
        while let Some(named) = self.0.get(next).filter(|named| named.level <= depth) {
            let (name, ty) = (named.name.clone(), named.ty);
            let level = named.level.saturating_add(1);
            out.push('\n');
            if let Some(comment) = comment(ty.node, None) {
                out.push_str(&comment);
                out.push('\n');
            }
            if ty.node.contains_key("properties") {
                let members = self.properties(ty, |_| true, level, 0);
                out.push_str(&format!("interface {name} {}\n", block(&members, 0)));
            } else {
                let text = self.text(ty, level, 0);
                out.push_str(&after(&format!("type {name} ="), &text));
                out.push_str(";\n");
            }
            next = next.saturating_add(1);
        }
        let rest = self.0.iter().skip(next);
        (out, rest.map(|named| named.name.as_str()).collect())
    }
}

/// The object `name` with `methods`, and `depth` levels of the types they
/// name. `asked` is the name `describe` was given, which a reader asks
/// again for more.
pub(crate) fn object(
    name: &str,
    description: Option<&str>,
    methods: &[MethodSpec],
    asked: &str,
    depth: usize,
) -> String {
    let mut types = Types::default();
    let members: Vec<Member> = methods
        .iter()
        .map(|method| (Some(doc(method.description)), types.signature(method)))
        .collect();
    let mut out = description.map_or_else(String::new, |text| doc(text) + "\n");
    out.push_str(&format!("declare const {name}: {};\n", block(&members, 0)));
    declare_types(&mut types, &mut out, asked, depth);
    out
}

/// Add to `out`, which declares `asked`, `depth` levels of the types it
/// names, and how to read more.
fn declare_types(types: &mut Types<'_>, out: &mut String, asked: &str, depth: usize) {
    let (declared, rest) = types.declare(depth);
    out.push_str(&declared);
    if !rest.is_empty() {
        out.push_str(&format!(
            "\n// Not declared: {}. describe({}, {}) declares them.\n",
            rest.join(", "),
            Value::from(asked),
            depth.saturating_add(1)
        ));
    }
}

/// The members of `class` that `wanted` names. Its constructor takes a
/// `FileVFD` where scripts have them (`files`).
fn class_members<'a>(
    types: &mut Types<'a>,
    class: &'a Class,
    wanted: impl Fn(&str) -> bool,
    files: bool,
) -> Vec<Member> {
    let mut members = Vec::new();
    if wanted("constructor") {
        let source = if files { "FileVFD | string" } else { "string" };
        members.push((
            Some(doc("Parses `source`; empty without one.")),
            format!("constructor(source?: {source})"),
        ));
    }
    members.extend(types.properties(Type::of(&class.fields), &wanted, 1, 1));
    if wanted(TO_STRING) {
        members.push((
            Some(doc(
                "The file's text, made from the fields as they are now. Throws, naming the field, \
                 when one would break the file.",
            )),
            format!("{TO_STRING}(): string"),
        ));
    }
    for function in &class.functions {
        if wanted(function.name) {
            members.push((
                Some(doc(function.description)),
                format!("static {}", types.function(function)),
            ));
        }
    }
    members
}

/// The namespace `namespace`, or only what `path` leads to in it: a
/// function, a class, or `Class.member`; `None` when that is nothing.
pub(crate) fn namespace(
    namespace: &Namespace,
    path: Option<&str>,
    files: bool,
    asked: &str,
    depth: usize,
) -> Option<String> {
    let (item, member) = match path.map(|path| path.split_once('.').unwrap_or((path, ""))) {
        None => (None, None),
        Some((item, "")) => (Some(item), None),
        Some((item, member)) => (Some(item), Some(member)),
    };
    let mut types = Types::default();
    let mut items = String::new();
    for class in &namespace.classes {
        if item.is_some_and(|item| item != class.name) {
            continue;
        }
        let wanted = |name: &str| member.is_none_or(|member| member == name);
        let members = class_members(&mut types, class, wanted, files);
        if members.is_empty() {
            continue;
        }
        if member.is_none() {
            items.push_str(&format!("  {}\n", doc(class.description)));
        }
        items.push_str(&format!("  class {} {}\n", class.name, block(&members, 1)));
    }
    for function in &namespace.functions {
        if member.is_none() && item.is_none_or(|item| item == function.name) {
            items.push_str(&format!(
                "  {}\n  function {};\n",
                doc(function.description),
                types.function(function)
            ));
        }
    }
    if items.is_empty() {
        return None;
    }
    let mut out = match item {
        None => doc(namespace.description) + "\n",
        Some(_) => String::new(),
    };
    out.push_str(&format!(
        "declare namespace {} {{\n{items}}}\n",
        namespace.name
    ));
    declare_types(&mut types, &mut out, asked, depth);
    Some(out)
}

/// The namespace as the index lists it: what it and its classes are, and
/// their members without what they do.
pub(crate) fn namespace_line(namespace: &Namespace, files: bool) -> String {
    let mut types = Types::default();
    let mut out = format!(
        "{}\ndeclare namespace {} {{\n",
        doc(namespace.description),
        namespace.name
    );
    for class in &namespace.classes {
        let members: Vec<Member> = class_members(&mut types, class, |_| true, files)
            .into_iter()
            .map(|(_, text)| (None, text))
            .collect();
        out.push_str(&format!(
            "  {}\n  class {} {}\n",
            doc(class.description),
            class.name,
            block(&members, 1)
        ));
    }
    for function in &namespace.functions {
        out.push_str(&format!("  function {};\n", types.function(function)));
    }
    out.push_str("}\n");
    out
}

/// The object `name` as the index lists it: the calls of its methods
/// without what they do, and none of the types they name.
pub(crate) fn object_line(name: &str, description: &str, methods: &[MethodSpec]) -> String {
    let mut types = Types::default();
    let members: Vec<Member> = methods
        .iter()
        .map(|method| (None, types.signature(method)))
        .collect();
    format!(
        "{}\ndeclare const {name}: {};\n",
        doc(description),
        block(&members, 0)
    )
}

/// The class `class`, or only its member `member`; `None` when it has none
/// of that name.
pub(crate) fn class(class: &ClassSpec, member: Option<&str>) -> Option<String> {
    let members: Vec<Member> = class
        .members
        .iter()
        .filter(|known| member.is_none_or(|name| known.name == name))
        .map(|known| (Some(doc(known.description)), known.signature.to_owned()))
        .collect();
    if members.is_empty() {
        return None;
    }
    let body = format!("declare {} {}\n", class.head, block(&members, 0));
    Some(match member {
        Some(_) => body,
        None => format!("{}\n{body}", doc(class.description)),
    })
}

/// The class as the index lists it: its members without what they do.
pub(crate) fn class_line(class: &ClassSpec) -> String {
    let members: Vec<Member> = class
        .members
        .iter()
        .map(|member| (None, member.signature.to_owned()))
        .collect();
    format!(
        "{}\ndeclare {} {}\n",
        doc(class.description),
        class.head,
        block(&members, 0)
    )
}

/// The function `function`, as `describe` and the index declare it.
pub(crate) fn function(function: &FunctionSpec) -> String {
    format!(
        "{}\ndeclare {};\n",
        doc(function.description),
        function.signature
    )
}

fn union(members: impl Iterator<Item = impl Into<String>>) -> String {
    let members: Vec<String> = members.map(Into::into).collect();
    members.join(" | ")
}

/// `members` in braces, one per line; the closing brace is indented by
/// `indent`.
fn block(members: &[Member], indent: usize) -> String {
    let pad = "  ".repeat(indent);
    let mut out = "{\n".to_owned();
    for (comment, text) in members {
        if let Some(comment) = comment {
            out.push_str(&format!("{pad}  {comment}\n"));
        }
        out.push_str(&format!("{pad}  {text};\n"));
    }
    out.push_str(&pad);
    out.push('}');
    out
}

/// `text` after `head`, on the same line unless it starts its own.
fn after(head: &str, text: &str) -> String {
    let space = if text.starts_with('\n') { "" } else { " " };
    format!("{head}{space}{text}")
}

fn required(node: &Node) -> &[Value] {
    node.get("required")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// A property's name, quoted unless it is an identifier.
fn key(name: &str) -> String {
    let identifier = !name.starts_with(|first: char| first.is_ascii_digit())
        && !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$'));
    if identifier {
        name.to_owned()
    } else {
        Value::from(name).to_string()
    }
}

/// `text` as a comment of one line.
fn doc(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    format!("/** {} */", words.join(" ").replace("*/", "*\\/"))
}

/// What `node` says beside its type: its description, the range of a
/// number, and `default`, its value when it is left out.
fn comment(node: &Node, default: Option<&Value>) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(description) = node.get("description").and_then(Value::as_str) {
        parts.push(description.to_owned());
    }
    if let Some(range) = range(node) {
        parts.push(format!("{range}."));
    }
    if let Some(range) = node.get("items").and_then(Value::as_object).and_then(range) {
        parts.push(format!("Each {range}."));
    }
    match default {
        None | Some(Value::Null) => {}
        Some(Value::Array(items)) if items.is_empty() => {}
        Some(Value::Object(fields)) if fields.is_empty() => {}
        Some(default) => parts.push(format!("Default {default}.")),
    }
    (!parts.is_empty()).then(|| doc(&parts.join(" ")))
}

/// The bounds of a number, without those its Rust type has anyway.
fn range(node: &Node) -> Option<String> {
    let (least, most) = match node.get("format").and_then(Value::as_str) {
        Some("uint8") => (Some(0), Some(i64::from(u8::MAX))),
        Some("uint16") => (Some(0), Some(i64::from(u16::MAX))),
        Some("int8") => (Some(i64::from(i8::MIN)), Some(i64::from(i8::MAX))),
        Some("int16") => (Some(i64::from(i16::MIN)), Some(i64::from(i16::MAX))),
        Some(format) if format.starts_with("uint") => (Some(0), None),
        _ => (None, None),
    };
    let bound = |key: &str, natural: Option<i64>| {
        node.get(key)
            .filter(|bound| natural.is_none() || bound.as_i64() != natural)
    };
    match (bound("minimum", least), bound("maximum", most)) {
        (Some(least), Some(most)) => Some(format!("{least} to {most}")),
        (Some(least), None) => Some(format!(">= {least}")),
        (None, Some(most)) => Some(format!("<= {most}")),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    /// How a track is encoded.
    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(tag = "codec", rename_all = "snake_case")]
    enum Encoder {
        /// Lossless.
        Flac,
        Opus {
            kbps: u32,
        },
    }

    #[derive(Serialize, Deserialize, JsonSchema)]
    #[serde(rename_all = "lowercase")]
    enum Layout {
        Mono,
        Stereo,
    }

    fn quality() -> u8 {
        5
    }

    #[derive(Serialize, Deserialize, JsonSchema)]
    struct Track {
        encoder: Encoder,
        layout: Option<Layout>,
        #[serde(default = "quality")]
        #[schemars(range(min = 1, max = 9))]
        quality: u8,
        #[serde(default)]
        #[schemars(rename = "x-tags")]
        tags: BTreeMap<String, String>,
    }

    /// Not shown: the method says what it is.
    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct AddArgs {
        /// The tracks,
        /// in order.
        tracks: Vec<Track>,
        into: Option<ai_toolset::WriteVfd<String>>,
        from: ai_toolset::ReadVfd<String>,
    }

    #[derive(Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct ListArgs {
        limit: Option<u32>,
    }

    fn methods() -> Vec<MethodSpec> {
        vec![
            MethodSpec {
                name: "add",
                description: "Add */ tracks.",
                input: Some(TypeSpec::input::<AddArgs>()),
                output: Some(TypeSpec::output::<Track>()),
            },
            MethodSpec {
                name: "list",
                description: "List.",
                input: Some(TypeSpec::input::<ListArgs>()),
                output: Some(TypeSpec::output::<Vec<Track>>()),
            },
            MethodSpec {
                name: "any",
                description: "Any.",
                input: None,
                output: None,
            },
        ]
    }

    #[test]
    fn depth_is_how_many_levels_of_types_are_declared() {
        let methods = methods();
        let add = methods.get(..1).unwrap();
        let signature = "declare const t: {\n  /** Add *\\/ tracks. */\n  \
                         add(input: AddArgs): Promise<Track>;\n};\n";
        assert_eq!(
            object("t", None, add, "t.add", 0),
            format!(
                "{signature}\n// Not declared: AddArgs, Track. describe(\"t.add\", 1) declares \
                 them.\n"
            )
        );
        // The argument's `Track` may leave out what the result's always has.
        let one = "\ninterface AddArgs {\n  from: FileVFD | DirectoryVFD;\n  \
                   into?: DirectoryVFD;\n  /** The tracks, in order. */\n  \
                   tracks: Track2[];\n}\n\
                   \ninterface Track {\n  encoder: Encoder;\n  layout: Layout | null;\n  \
                   /** 1 to 9. */\n  quality: integer;\n  \
                   \"x-tags\": Record<string, string>;\n}\n";
        assert_eq!(
            object("t", None, add, "t.add", 1),
            format!(
                "{signature}{one}\n// Not declared: Track2, Encoder, Layout. \
                 describe(\"t.add\", 2) declares them.\n"
            )
        );
        let two = "\ninterface Track2 {\n  encoder: Encoder;\n  layout?: Layout | null;\n  \
                   /** 1 to 9. Default 5. */\n  quality?: integer;\n  \
                   \"x-tags\"?: Record<string, string>;\n}\n\
                   \n/** How a track is encoded. */\ntype Encoder =\n  /** Lossless. */\n  \
                   | { codec: \"flac\" }\n  | { codec: \"opus\"; kbps: integer };\n\
                   \ntype Layout = \"mono\" | \"stereo\";\n";
        assert_eq!(
            object("t", None, add, "t.add", 2),
            format!("{signature}{one}{two}")
        );
    }

    #[test]
    fn the_index_has_signatures_alone() {
        assert_eq!(
            object_line("t", "Tracks.", &methods()),
            "/** Tracks. */\ndeclare const t: {\n  add(input: AddArgs): Promise<Track>;\n  \
             list(input?: ListArgs): Promise<Track[]>;\n  any(): Promise<unknown>;\n};\n"
        );
    }

    #[test]
    fn a_type_that_names_itself_is_declared_once() {
        #[derive(Serialize, JsonSchema)]
        struct Tree {
            children: Vec<Tree>,
        }
        let methods = [MethodSpec {
            name: "tree",
            description: "The tree.",
            input: None,
            output: Some(TypeSpec::output::<Tree>()),
        }];
        assert_eq!(
            object("t", None, &methods, "t", 9),
            "declare const t: {\n  /** The tree. */\n  tree(): Promise<Tree>;\n};\n\
             \ninterface Tree {\n  children: Tree[];\n}\n"
        );
    }
}
