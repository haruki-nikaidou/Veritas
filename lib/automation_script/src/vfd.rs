//! The VFD classes: `VirtualFileDescriptor` and its subclasses `FileVFD`
//! and `DirectoryVFD`, over the session's [`FileSystem`].
//!
//! A VFD keeps its canonical path in native data, which only the
//! constructors and the file system's answers set: a script cannot make
//! one that skipped the constructor's check by giving an object the
//! prototype, and an object without the data is refused as a receiver or
//! an argument. A method that reaches the file system is a host call with
//! the receiver's path and answers a Promise; a constructor's check is one
//! too, made while the script waits.

use crate::calls::{block_on, promised, start};
use crate::convert;
use crate::files::{Child, FileSystem, Node};
use crate::memory::{paused, release};
use crate::session::{check_memory, files, free_memory, js_error};
use boa_engine::class::{Class, ClassBuilder};
use boa_engine::object::FunctionObjectBuilder;
use boa_engine::object::builtins::{JsArray, JsArrayBuffer, JsUint8Array};
use boa_engine::property::Attribute;
use boa_engine::{
    Context, JsData, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction,
    js_string,
};
use boa_gc::{Finalize, Trace};
use bytes::Bytes;
use serde_json::json;
use std::sync::Arc;

/// The base class; never built itself.
#[derive(Debug, Trace, Finalize, JsData)]
pub(crate) struct Vfd;

/// A `FileVFD`.
#[derive(Debug, Trace, Finalize, JsData)]
pub(crate) struct FileVfd {
    path: String,
}

/// A `DirectoryVFD`.
#[derive(Debug, Trace, Finalize, JsData)]
pub(crate) struct DirectoryVfd {
    path: String,
}

/// The path of the VFD `object` and whether it is a directory.
pub(crate) fn of(object: &JsObject) -> Option<(String, bool)> {
    if let Some(file) = object.downcast_ref::<FileVfd>() {
        return Some((file.path.clone(), false));
    }
    object
        .downcast_ref::<DirectoryVfd>()
        .map(|directory| (directory.path.clone(), true))
}

/// Register the classes, the subclasses' prototypes and constructors
/// inheriting from the base's.
pub(crate) fn register(context: &mut Context) -> JsResult<()> {
    context.register_global_class::<Vfd>()?;
    context.register_global_class::<FileVfd>()?;
    context.register_global_class::<DirectoryVfd>()?;
    let missing = || js_error("a VFD class is not registered");
    let base = context.get_global_class::<Vfd>().ok_or_else(missing)?;
    for class in [
        context.get_global_class::<FileVfd>().ok_or_else(missing)?,
        context
            .get_global_class::<DirectoryVfd>()
            .ok_or_else(missing)?,
    ] {
        class.prototype().set_prototype(Some(base.prototype()));
        class.constructor().set_prototype(Some(base.constructor()));
    }
    Ok(())
}

fn type_error(message: impl Into<std::borrow::Cow<'static, str>>) -> boa_engine::JsError {
    JsNativeError::typ().with_message(message).into()
}

/// The receiver's path, when it is a `FileVFD`.
fn file_path(this: &JsValue) -> JsResult<String> {
    this.as_object()
        .and_then(|object| {
            object
                .downcast_ref::<FileVfd>()
                .map(|file| file.path.clone())
        })
        .ok_or_else(|| type_error("not a FileVFD"))
}

/// The receiver's path, when it is a `DirectoryVFD`.
fn directory_path(this: &JsValue) -> JsResult<String> {
    this.as_object()
        .and_then(|object| {
            object
                .downcast_ref::<DirectoryVfd>()
                .map(|directory| directory.path.clone())
        })
        .ok_or_else(|| type_error("not a DirectoryVFD"))
}

/// A new `FileVFD` of `path`, which the file system made canonical.
fn file(path: String, context: &mut Context) -> JsResult<JsValue> {
    FileVfd::from_data(FileVfd { path }, context).map(JsValue::from)
}

/// A new `DirectoryVFD` of `path`, which the file system made canonical.
fn directory(path: String, context: &mut Context) -> JsResult<JsValue> {
    DirectoryVfd::from_data(DirectoryVfd { path }, context).map(JsValue::from)
}

/// The constructors' arguments: the path, and `create` (default true).
fn constructed(args: &[JsValue], context: &mut Context) -> JsResult<(String, bool)> {
    let path = args
        .first()
        .and_then(JsValue::as_string)
        .ok_or_else(|| type_error("a path is needed, e.g. \"/session/notes.md\""))?
        .to_std_string_escaped();
    let create = match args.get(1).and_then(JsValue::as_object) {
        Some(options) => {
            let create = options.get(js_string!("create"), context)?;
            create.is_undefined() || create.to_boolean()
        }
        None => true,
    };
    Ok((path, create))
}

/// `name` in directory `path`: one segment.
fn child(fs: &dyn FileSystem, path: &str, name: &JsValue, directory: bool) -> JsResult<String> {
    let name = name
        .as_string()
        .ok_or_else(|| type_error("a name is needed"))?
        .to_std_string_escaped();
    if name.is_empty() || name.contains('/') {
        return Err(type_error("a name is one path segment, without /"));
    }
    fs.canonical(&format!("{path}/{name}"), directory)
        .map_err(|error| js_error(error.message))
}

/// What `data` stores: a `Uint8Array`'s bytes or a string as UTF-8.
fn body(data: &JsValue, context: &mut Context) -> JsResult<Bytes> {
    if let Some(text) = data.as_string() {
        return Ok(paused(|| Bytes::from(text.to_std_string_lossy())));
    }
    let array =
        as_uint8_array(data).ok_or_else(|| type_error("data is a Uint8Array or a string"))?;
    with_bytes(&array, context, |bytes| {
        paused(|| Bytes::copy_from_slice(bytes))
    })
}

/// `value`, when it is a `Uint8Array`.
pub(crate) fn as_uint8_array(value: &JsValue) -> Option<JsUint8Array> {
    JsUint8Array::from_object(value.as_object()?.clone()).ok()
}

/// What `read` makes of the bytes of `array`, where they are; it must not
/// run the engine, which may move or change them.
pub(crate) fn with_bytes<T>(
    array: &JsUint8Array,
    context: &mut Context,
    read: impl FnOnce(&[u8]) -> T,
) -> JsResult<T> {
    let offset = array.byte_offset(context)?;
    let length = array.byte_length(context)?;
    let buffer = array.buffer(context)?;
    let buffer = buffer
        .as_object()
        .and_then(|buffer| JsArrayBuffer::from_object(buffer.clone()).ok())
        .ok_or_else(|| type_error("the Uint8Array's buffer cannot be read"))?;
    let data = buffer
        .data()
        .ok_or_else(|| type_error("the Uint8Array's buffer is detached"))?;
    let end = offset.saturating_add(length);
    let bytes = data
        .get(offset..end)
        .ok_or_else(|| type_error("the Uint8Array is out of its buffer"))?;
    Ok(read(bytes))
}

/// `bytes` as a new `Uint8Array`; its buffer is refused past the memory
/// limit.
pub(crate) fn uint8_array(bytes: &[u8], context: &mut Context) -> JsResult<JsValue> {
    let buffer = JsArrayBuffer::new(bytes.len(), context)?;
    if let Some(mut data) = buffer.data_mut() {
        data.copy_from_slice(bytes);
    }
    JsUint8Array::from_array_buffer(buffer, context).map(JsValue::from)
}

/// A native method or accessor.
type Native = fn(&JsValue, &[JsValue], &mut Context) -> JsResult<JsValue>;

/// The file system, after the memory check every VFD call starts with.
fn begin() -> JsResult<Arc<dyn FileSystem>> {
    check_memory()?;
    files()
}

impl Class for Vfd {
    const NAME: &'static str = "VirtualFileDescriptor";

    fn init(class: &mut ClassBuilder<'_>) -> JsResult<()> {
        let getters: [(&str, Native); 2] = [("path", get_path), ("canSend", get_can_send)];
        for (name, getter) in getters {
            let realm = class.context().realm().clone();
            let getter = FunctionObjectBuilder::new(&realm, NativeFunction::from_fn_ptr(getter))
                .name(JsString::from(format!("get {name}").as_str()))
                .length(0)
                .build();
            class.accessor(
                JsString::from(name),
                Some(getter),
                None,
                Attribute::CONFIGURABLE,
            );
        }
        Ok(())
    }

    fn data_constructor(_: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<Self> {
        Err(type_error(
            "VirtualFileDescriptor is not built itself: build a FileVFD or a DirectoryVFD",
        ))
    }
}

fn get_path(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let (path, _) = this
        .as_object()
        .and_then(|object| of(&object))
        .ok_or_else(|| type_error("not a VirtualFileDescriptor"))?;
    Ok(JsString::from(path.as_str()).into())
}

fn get_can_send(this: &JsValue, _: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let (path, _) = this
        .as_object()
        .and_then(|object| of(&object))
        .ok_or_else(|| type_error("not a VirtualFileDescriptor"))?;
    Ok(files()?.can_send(&path).into())
}

impl Class for FileVfd {
    const NAME: &'static str = "FileVFD";
    const LENGTH: usize = 1;

    fn init(class: &mut ClassBuilder<'_>) -> JsResult<()> {
        let methods: [(&str, usize, Native); 7] = [
            ("read", 0, file_read),
            ("readText", 0, file_read_text),
            ("write", 1, file_write),
            ("stat", 0, file_stat),
            ("copyTo", 1, file_copy_to),
            ("remove", 0, file_remove),
            ("grantRead", 0, file_grant_read),
        ];
        for (name, length, method) in methods {
            class.method(
                JsString::from(name),
                length,
                NativeFunction::from_fn_ptr(method),
            );
        }
        Ok(())
    }

    fn data_constructor(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<Self> {
        let fs = begin()?;
        let (path, create) = constructed(args, context)?;
        let path = fs
            .canonical(&path, false)
            .map_err(|error| js_error(error.message))?;
        if !create {
            match block_on(|| fs.stat(&path))? {
                Some(Node::File { .. }) => {}
                Some(Node::Directory) => return Err(js_error("that path is a directory")),
                None => return Err(js_error("no such file")),
            }
        }
        Ok(Self { path })
    }
}

fn file_read(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = file_path(this)?;
        let max = u64::try_from(free_memory()).unwrap_or(u64::MAX);
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.read(&path, max).await }
            },
            |bytes: &Bytes, context| uint8_array(bytes, context),
        )
    })
}

fn file_read_text(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = file_path(this)?;
        // A string may take two bytes a character.
        let max = u64::try_from(free_memory() / 2).unwrap_or(u64::MAX);
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.read(&path, max).await }
            },
            |bytes: &Bytes, _| {
                // Other reads may have taken the memory since this one
                // was allowed.
                if bytes.len() > free_memory() / 2 {
                    return Err(js_error(
                        "the file is larger than what the script's memory has left",
                    ));
                }
                std::str::from_utf8(bytes)
                    .map(|text| JsString::from(text).into())
                    .map_err(|_| js_error("the file is not UTF-8 text: read() its bytes"))
            },
        )
    })
}

fn file_write(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = file_path(this)?;
        let body = body(&args.first().cloned().unwrap_or_default(), context)?;
        let written = start(
            context,
            || {
                let (path, body) = (path.clone(), body.clone());
                async move { fs.write(&path, body).await }
            },
            |_, _| Ok(JsValue::undefined()),
        );
        // Made without counting.
        release(body);
        written
    })
}

fn file_stat(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = file_path(this)?;
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.stat(&path).await }
            },
            |node: &Option<Node>, context| match node {
                Some(Node::File {
                    size_bytes,
                    modified,
                }) => JsValue::from_json(
                    &json!({ "size_bytes": size_bytes, "modified": modified }),
                    context,
                ),
                Some(Node::Directory) => Err(js_error("that path is a directory")),
                None => Err(js_error("no such file")),
            },
        )
    })
}

fn file_copy_to(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let from = file_path(this)?;
        let (target, directory) = args
            .first()
            .and_then(JsValue::as_object)
            .and_then(|target| of(&target))
            .ok_or_else(|| type_error("copyTo takes a DirectoryVFD or a FileVFD"))?;
        let to = if directory {
            let name = from.rsplit('/').next().unwrap_or_default();
            fs.canonical(&format!("{target}/{name}"), false)
                .map_err(|error| js_error(error.message))?
        } else {
            target
        };
        let copy = to.clone();
        start(
            context,
            || {
                let (from, to) = (from.clone(), to.clone());
                async move { fs.copy(&from, &to).await }
            },
            move |_, context| file(copy, context),
        )
    })
}

fn file_remove(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = file_path(this)?;
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.remove(&path).await }
            },
            |existed: &bool, _| Ok((*existed).into()),
        )
    })
}

/// The Promise of a grant token on `path`, which `receiver` reads from the
/// VFD the method is called on.
fn grant(
    this: &JsValue,
    receiver: fn(&JsValue) -> JsResult<String>,
    directory: bool,
    write: bool,
    context: &mut Context,
) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = receiver(this)?;
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.grant(&path, directory, write).await }
            },
            |token: &String, _| Ok(JsString::from(token.as_str()).into()),
        )
    })
}

fn file_grant_read(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    grant(this, file_path, false, false, context)
}

impl Class for DirectoryVfd {
    const NAME: &'static str = "DirectoryVFD";
    const LENGTH: usize = 1;

    fn init(class: &mut ClassBuilder<'_>) -> JsResult<()> {
        let methods: [(&str, usize, Native); 7] = [
            ("list", 0, directory_list),
            ("file", 1, directory_file),
            ("dir", 1, directory_dir),
            ("write", 2, directory_write),
            ("remove", 0, directory_remove),
            ("grantRead", 0, directory_grant_read),
            ("grantWrite", 0, directory_grant_write),
        ];
        for (name, length, method) in methods {
            class.method(
                JsString::from(name),
                length,
                NativeFunction::from_fn_ptr(method),
            );
        }
        Ok(())
    }

    fn data_constructor(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<Self> {
        let fs = begin()?;
        let (path, create) = constructed(args, context)?;
        let path = fs
            .canonical(&path, true)
            .map_err(|error| js_error(error.message))?;
        if create {
            block_on(|| fs.make_dir(&path))?;
        } else {
            match block_on(|| fs.stat(&path))? {
                Some(Node::Directory) => {}
                Some(Node::File { .. }) => return Err(js_error("that path is a file")),
                None => return Err(js_error("no such directory")),
            }
        }
        Ok(Self { path })
    }
}

fn directory_list(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = directory_path(this)?;
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.list(&path).await }
            },
            |children: &Vec<Child>, context| {
                let mut entries = Vec::with_capacity(children.len());
                for child in children {
                    let path = child.path.clone();
                    entries.push(if child.directory {
                        directory(path, context)?
                    } else {
                        file(path, context)?
                    });
                }
                Ok(JsArray::from_iter(entries, context).into())
            },
        )
    })
}

fn directory_file(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let fs = begin()?;
    let path = directory_path(this)?;
    let path = child(
        fs.as_ref(),
        &path,
        &args.first().cloned().unwrap_or_default(),
        false,
    )?;
    file(path, context)
}

fn directory_dir(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = directory_path(this)?;
        let path = child(
            fs.as_ref(),
            &path,
            &args.first().cloned().unwrap_or_default(),
            true,
        )?;
        let made = path.clone();
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.make_dir(&path).await }
            },
            move |_, context| directory(made, context),
        )
    })
}

fn directory_write(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = directory_path(this)?;
        let path = child(
            fs.as_ref(),
            &path,
            &args.first().cloned().unwrap_or_default(),
            false,
        )?;
        let body = body(&args.get(1).cloned().unwrap_or_default(), context)?;
        let stored = path.clone();
        let written = start(
            context,
            || {
                let (path, body) = (path.clone(), body.clone());
                async move { fs.write(&path, body).await }
            },
            move |_, context| file(stored, context),
        );
        // Made without counting.
        release(body);
        written
    })
}

fn directory_remove(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    promised(context, |context| {
        let fs = begin()?;
        let path = directory_path(this)?;
        start(
            context,
            || {
                let path = path.clone();
                async move { fs.remove_dir(&path).await }
            },
            |existed: &bool, _| Ok((*existed).into()),
        )
    })
}

fn directory_grant_read(this: &JsValue, _: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    grant(this, directory_path, true, false, context)
}

fn directory_grant_write(
    this: &JsValue,
    _: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    grant(this, directory_path, true, true, context)
}

/// How `console` shows `object`, when it is a VFD or a `Uint8Array`.
pub(crate) fn logged(object: &JsObject, context: &mut Context) -> Option<String> {
    if of(object).is_none() && !object.is::<boa_engine::builtins::typed_array::TypedArray>() {
        return None;
    }
    convert::to_json(&object.clone().into(), convert::Mode::Output, context)
        .ok()
        .flatten()
        .map(|value| match value {
            serde_json::Value::String(text) => text,
            other => other.to_string(),
        })
}
