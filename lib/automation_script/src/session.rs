//! A script session: one thread owning one boa `Context`, run as a REPL.
//!
//! Each input is a direct `eval` called from the scope of the previous
//! input: it gets a lexical scope of its own (so declaring a name again
//! shadows it instead of failing) nested in the earlier ones (so what they
//! declared stays reachable). [`SCOPE`] is appended to every input; the
//! function declaration is hoisted before the input's code runs, closes over
//! the input's scope, and is handed back as the scope of the next input,
//! even when the input throws. A declaration leaves the completion value
//! alone, and it follows a line break, so positions in errors stay those of
//! the input.

use std::{cell::RefCell, rc::Rc, sync::Arc, sync::mpsc, time::Duration};

use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, Source,
    context::{ContextBuilder, HostHooks},
    error::{EngineError, PanicError, RuntimeLimitError},
    gc,
    object::ObjectInitializer,
    property::Attribute,
};
use serde_json::Value;
use tokio::sync::oneshot;
use tracing::{Instrument, Span};

use crate::convert::{self, Mode};
use crate::files::{FileSystem, SHOW};
use crate::host::{Globals, HostError, describe};
use crate::namespace::{self, Namespace};
use crate::picture::{self, Picture};
use crate::{memory, vfd};

/// The scope an input runs in: it evaluates the input and hands the next
/// scope to `__repl_box.next`. An input that declares nothing of this name,
/// such as one that fails to parse, hands back the scope it ran in.
const SCOPE: &str = "function __repl_next(__repl_source, __repl_box) { \
                     try { return eval(__repl_source) } finally { __repl_box.next = __repl_next } }";

/// How error backtraces show [`SCOPE`]'s frame, after `at `.
const SCOPE_FRAME: &str = "__repl_next ";

/// What one session may use.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Loop iterations per loop.
    pub loop_iterations: u64,
    /// Depth of recursive calls.
    pub recursion: usize,
    /// Host calls in one `eval`, the VFD methods' included.
    pub host_calls_per_eval: u32,
    /// Time one host call may take.
    pub host_call_timeout: Duration,
    /// Time one `eval` may take.
    pub eval_timeout: Duration,
    /// Size of the code of one `eval`.
    pub max_code_bytes: usize,
    /// Size of the JSON result of one `eval`: the printed values and the
    /// value of the last expression together.
    pub max_result_bytes: usize,
    /// Size of the console lines kept from one `eval`.
    pub max_log_bytes: usize,
    /// What the session's thread may hold, whatever allocates it: its
    /// bindings persist across inputs, so the limit is the session's.
    pub max_memory_bytes: usize,
    /// Pictures the session shows, over all its inputs: who reads them sees
    /// every one again with each later answer.
    pub max_pictures: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            loop_iterations: 1_000_000,
            recursion: 128,
            host_calls_per_eval: 65_536,
            host_call_timeout: Duration::from_secs(15),
            eval_timeout: Duration::from_secs(60),
            max_code_bytes: 32 * 1024,
            max_result_bytes: 64 * 1024,
            max_log_bytes: 16 * 1024,
            max_memory_bytes: 512 * 1024 * 1024,
            max_pictures: 32,
        }
    }
}

/// A value an input printed with `print(name, value)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    pub name: String,
    pub value: Value,
}

/// The outcome of one input.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalOutput {
    /// The value of the last expression (`null` for `undefined`), or why the
    /// input failed.
    pub result: Result<Value, ScriptError>,
    /// The values the input printed, in order, up to where it ended.
    pub outputs: Vec<Output>,
    /// The pictures the input showed, in order, up to where it ended.
    pub pictures: Vec<Picture>,
    /// The console lines the input wrote, up to where it ended.
    pub logs: Vec<String>,
}

/// Why an input failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ScriptError {
    /// An uncaught exception or a syntax error.
    #[error("{0}")]
    Thrown(String),
    /// A limit was hit: "loop iterations", "recursion", "code size",
    /// "result size", or "memory" (the input was stopped and the session
    /// kept what earlier inputs declared).
    #[error("limit exceeded: {0}")]
    Limit(&'static str),
    /// The session held more than [`Limits::max_memory_bytes`] after the
    /// input: it started over, without what earlier inputs declared.
    #[error(
        "limit exceeded: memory; the session started over, and what earlier inputs declared is gone"
    )]
    OutOfMemory,
}

/// Why the session could not answer.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The input ran past its time.
    #[error("the script timed out")]
    Timeout,
    /// The session's thread is gone.
    #[error("the script session ended")]
    Closed,
}

struct Job {
    code: String,
    reply: oneshot::Sender<EvalOutput>,
    /// The span the input runs in; its host calls are inside.
    span: Span,
}

/// A JavaScript REPL: what an input declares stays reachable from the later
/// inputs of the session, and a later input may declare the same name again.
///
/// Dropping it ends its thread once the running `eval`, if any, returns.
pub struct ScriptSession {
    jobs: mpsc::Sender<Job>,
    eval_timeout: Duration,
}

impl ScriptSession {
    /// Starts the session's thread with `globals`. Refused unless
    /// [`Allocator`](crate::Allocator) is the global allocator, without
    /// which the memory limit could not hold.
    pub fn spawn(
        globals: Globals,
        limits: Limits,
        runtime: tokio::runtime::Handle,
    ) -> std::io::Result<Self> {
        if !memory::installed() {
            return Err(std::io::Error::other(
                "automation_script::Allocator is not the global allocator",
            ));
        }
        let (jobs, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("automation-script".into())
            .spawn(move || run(globals, limits, runtime, &receiver))?;
        Ok(Self {
            jobs,
            eval_timeout: limits.eval_timeout,
        })
    }

    /// Runs `code` as the next input.
    pub async fn eval(&self, code: String) -> Result<EvalOutput, SessionError> {
        // An input that times out still runs: its caller's span must not wait
        // for it.
        let span = telemetry::detached(tracing::info_span!(
            parent: None,
            "Service:ScriptSession.eval",
            code_bytes = code.len(),
            outcome = tracing::field::Empty,
        ));
        let (reply, answer) = oneshot::channel();
        let job = Job {
            code,
            reply,
            span: span.clone(),
        };
        let answered = match self.jobs.send(job) {
            Ok(()) => match tokio::time::timeout(self.eval_timeout, answer).await {
                Ok(Ok(output)) => Ok(output),
                Ok(Err(_)) => Err(SessionError::Closed),
                Err(_) => Err(SessionError::Timeout),
            },
            Err(_) => Err(SessionError::Closed),
        };
        span.record("outcome", outcome(&answered));
        answered
    }
}

/// How an input ended, without what the script threw.
const fn outcome(answered: &Result<EvalOutput, SessionError>) -> &'static str {
    match answered {
        Ok(output) => match output.result {
            Ok(_) => "ok",
            Err(ScriptError::Thrown(_)) => "thrown",
            Err(ScriptError::Limit(_)) => "limit",
            Err(ScriptError::OutOfMemory) => "out_of_memory",
        },
        Err(SessionError::Timeout) => "timeout",
        Err(SessionError::Closed) => "closed",
    }
}

struct State {
    globals: Globals,
    methods: Vec<Vec<&'static str>>,
    runtime: tokio::runtime::Handle,
    limits: Limits,
    logs: Vec<String>,
    log_bytes: usize,
    outputs: Vec<Output>,
    output_bytes: usize,
    pictures: Vec<Picture>,
    /// How many pictures the session showed, those of earlier inputs too.
    pictures_shown: usize,
    host_calls: u32,
    /// A native call found the memory full and stopped the input.
    out_of_memory: bool,
    /// The running input's span, none between inputs.
    span: Span,
}

impl State {
    /// Count `size` more bytes of output; whether they fit
    /// [`Limits::max_result_bytes`]. What does not is not counted.
    fn count_output(&mut self, size: usize) -> bool {
        let bytes = self.output_bytes.saturating_add(size);
        let fits = bytes <= self.limits.max_result_bytes;
        if fits {
            self.output_bytes = bytes;
        }
        fits
    }
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// `f` on the session's state; `None` outside a session's thread.
fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with_borrow_mut(|state| state.as_mut().map(f))
}

/// One context and the scope of its next input.
struct Repl {
    context: Context,
    scope: JsObject,
}

impl Repl {
    /// A fresh context with the session's globals; `None`, logged, when it
    /// cannot be made.
    fn start(globals: &Globals, limits: &Limits) -> Option<Self> {
        let mut context = match ContextBuilder::new().host_hooks(Rc::new(Hooks)).build() {
            Ok(context) => context,
            Err(error) => {
                tracing::error!(%error, "creating the script context failed");
                return None;
            }
        };
        context
            .runtime_limits_mut()
            .set_loop_iteration_limit(limits.loop_iterations);
        context
            .runtime_limits_mut()
            .set_recursion_limit(limits.recursion);
        if let Err(error) = register(&mut context, globals) {
            tracing::error!(%error, "registering the script globals failed");
            return None;
        }
        match context
            .eval(Source::from_bytes(&format!("({SCOPE})")))
            .map(|scope| scope.as_callable())
        {
            Ok(Some(scope)) => Some(Self { context, scope }),
            Ok(None) => {
                tracing::error!("the REPL scope is no function");
                None
            }
            Err(error) => {
                tracing::error!(%error, "creating the REPL scope failed");
                None
            }
        }
    }
}

/// The engine's hooks: an `ArrayBuffer` may take what the memory limit has
/// left.
struct Hooks;

impl HostHooks for Hooks {
    fn max_buffer_size(&self, _: &mut Context) -> u64 {
        u64::try_from(free_memory()).unwrap_or(u64::MAX)
    }
}

fn run(
    globals: Globals,
    limits: Limits,
    runtime: tokio::runtime::Handle,
    jobs: &mpsc::Receiver<Job>,
) {
    memory::start();
    let methods = globals
        .hosts
        .iter()
        .map(|host| host.methods().iter().map(|m| m.name).collect())
        .collect();
    STATE.with_borrow_mut(|state| {
        *state = Some(State {
            globals: globals.clone(),
            methods,
            runtime,
            limits,
            logs: Vec::new(),
            log_bytes: 0,
            outputs: Vec::new(),
            output_bytes: 0,
            pictures: Vec::new(),
            pictures_shown: 0,
            host_calls: 0,
            out_of_memory: false,
            span: Span::none(),
        });
    });
    let Some(mut repl) = Repl::start(&globals, &limits) else {
        return;
    };
    while let Ok(Job { code, reply, span }) = jobs.recv() {
        with_state(|state| state.span = span);
        let mut output = eval(&mut repl, &code, &limits);
        // Allocated on the caller's thread, as the span was.
        memory::release(code);
        memory::release(with_state(|state| {
            std::mem::replace(&mut state.span, Span::none())
        }));
        if let Some(error) = memory_outcome() {
            output.result = Err(error);
        }
        if output.result == Err(ScriptError::OutOfMemory) {
            drop(repl);
            gc::force_collect();
            let Some(fresh) = Repl::start(&globals, &limits) else {
                let _ = reply.send(memory::hand_over(output));
                return;
            };
            repl = fresh;
        }
        // The caller may have timed out and gone.
        let _ = reply.send(memory::hand_over(output));
    }
}

/// How the input ended for memory: [`ScriptError::OutOfMemory`] when the
/// session holds more than its limit after a collection,
/// `Limit("memory")` when a native call stopped the input but the session
/// fits again.
fn memory_outcome() -> Option<ScriptError> {
    let stopped = with_state(|state| std::mem::take(&mut state.out_of_memory)).unwrap_or(false);
    if !stopped && memory::held() <= memory_limit() {
        return None;
    }
    gc::force_collect();
    if memory::held() > memory_limit() {
        Some(ScriptError::OutOfMemory)
    } else if stopped {
        Some(ScriptError::Limit("memory"))
    } else {
        None
    }
}

fn memory_limit() -> usize {
    with_state(|state| state.limits.max_memory_bytes).unwrap_or(0)
}

/// What the memory limit has left for a new allocation. Below half the
/// limit, garbage is collected first: buffers count little for boa's own
/// collector, so dropped ones may still be held.
pub(crate) fn free_memory() -> usize {
    let limit = memory_limit();
    let free = limit.saturating_sub(memory::held());
    if free >= limit / 2 {
        return free;
    }
    gc::force_collect();
    limit.saturating_sub(memory::held())
}

/// Where every native call starts: past the memory limit even after a
/// collection, the input stops with an error it cannot catch.
pub(crate) fn check_memory() -> JsResult<()> {
    if memory::held() <= memory_limit() {
        return Ok(());
    }
    gc::force_collect();
    if memory::held() <= memory_limit() {
        return Ok(());
    }
    with_state(|state| state.out_of_memory = true);
    Err(PanicError::new("the script's memory is full").into())
}

/// The session's file system.
pub(crate) fn files() -> JsResult<Arc<dyn FileSystem>> {
    with_state(|state| state.globals.files.clone())
        .flatten()
        .ok_or_else(|| js_error("this session has no files"))
}

/// Whether the VFD `path` can be handed to a tool.
pub(crate) fn can_send(path: &str) -> bool {
    files().is_ok_and(|files| files.can_send(path))
}

/// What a host call is handed for the VFD `path`.
pub(crate) fn send(path: &str, directory: bool) -> JsResult<Value> {
    files()?
        .send(path, directory)
        .map_err(|error| js_error(error.message))
}

/// Run the host call `call` makes, counted against
/// [`Limits::host_calls_per_eval`] and bounded by
/// [`Limits::host_call_timeout`]. It runs [`paused`](memory::paused): what
/// it allocates is the host's, and it must not touch the engine.
pub(crate) fn block_on<T, F>(call: impl FnOnce() -> F) -> JsResult<T>
where
    F: Future<Output = Result<T, HostError>>,
{
    let admitted = with_state(|state| {
        if state.host_calls >= state.limits.host_calls_per_eval {
            return None;
        }
        state.host_calls = state.host_calls.saturating_add(1);
        Some((
            state.runtime.clone(),
            state.limits.host_call_timeout,
            state.span.clone(),
        ))
    });
    let (runtime, timeout, span) = match admitted {
        Some(Some(admitted)) => admitted,
        Some(None) => return Err(js_error("too many host calls")),
        None => return Err(js_error("no session")),
    };
    let outcome = memory::paused(|| {
        runtime
            .block_on(async move { tokio::time::timeout(timeout, call()).await }.instrument(span))
    });
    match outcome {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(js_error(error.message)),
        Err(_) => Err(js_error("the call timed out")),
    }
}

/// The `index`th namespace of the session.
pub(crate) fn namespace(index: usize) -> Option<Arc<Namespace>> {
    with_state(|state| state.globals.namespaces.get(index).cloned()).flatten()
}

fn register(context: &mut Context, globals: &Globals) -> JsResult<()> {
    for (host_index, host) in globals.hosts.iter().enumerate() {
        let mut object = ObjectInitializer::new(context);
        for (method_index, method) in host.methods().iter().enumerate() {
            let function = NativeFunction::from_copy_closure(move |_, args, context| {
                call_host(host_index, method_index, args, context)
            });
            object.function(function, JsString::from(method.name), 0);
        }
        let object = object.build();
        context.register_global_property(JsString::from(host.name()), object, Attribute::all())?;
    }
    if globals.files.is_some() {
        vfd::register(context)?;
    }
    for (index, namespace) in globals.namespaces.iter().enumerate() {
        namespace::register(context, index, namespace)?;
    }
    if globals.has_show() {
        context.register_global_builtin_callable(
            JsString::from(SHOW.name),
            2,
            NativeFunction::from_copy_closure(show),
        )?;
    }
    let mut console = ObjectInitializer::new(context);
    for name in ["log", "info", "warn", "error"] {
        console.function(
            NativeFunction::from_copy_closure(console_line),
            JsString::from(name),
            0,
        );
    }
    let console = console.build();
    context.register_global_property(JsString::from("console"), console, Attribute::all())?;
    context.register_global_builtin_callable(
        JsString::from("describe"),
        1,
        NativeFunction::from_copy_closure(describe_global),
    )?;
    context.register_global_builtin_callable(
        JsString::from("print"),
        2,
        NativeFunction::from_copy_closure(print),
    )?;
    Ok(())
}

fn call_host(
    host_index: usize,
    method_index: usize,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    check_memory()?;
    let mut json_args = Vec::with_capacity(args.len());
    for arg in args {
        json_args.push(convert::to_json(arg, Mode::Argument, context)?.unwrap_or(Value::Null));
    }
    let json_args = memory::hand_over(json_args);
    let call = with_state(|state| {
        let host = Arc::clone(state.globals.hosts.get(host_index)?);
        let method = *state.methods.get(host_index)?.get(method_index)?;
        Some((host, method))
    })
    .flatten();
    let Some((host, method)) = call else {
        memory::release(json_args);
        return Err(js_error("no such method"));
    };
    let value = block_on(|| host.call(method, json_args))?;
    let result = JsValue::from_json(&value, context);
    memory::release(value);
    result
}

pub(crate) fn js_error(message: impl Into<std::borrow::Cow<'static, str>>) -> JsError {
    JsNativeError::error().with_message(message).into()
}

/// `describe(name, depth)`: the TypeScript declarations of the host object
/// or class `name`, or of its method `object.method`, with `depth` levels
/// (default 1) of the types they name. It reads what the objects say about
/// themselves, so it is no host call.
fn describe_global(_: &JsValue, args: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    check_memory()?;
    let Some(name) = args.first().and_then(JsValue::as_string) else {
        return Err(js_error(
            "describe takes the name of an object or of one of its methods",
        ));
    };
    let depth = match args.get(1).filter(|depth| !depth.is_undefined()) {
        None => 1,
        Some(depth) => match depth.as_number() {
            // The cast rounds down, and takes `Infinity` to the largest.
            Some(depth) if depth >= 0.0 => depth as usize,
            _ => return Err(js_error("describe's depth is a number from 0")),
        },
    };
    let name = name.to_std_string_escaped();
    with_state(|state| describe(&state.globals, &name, depth))
        .flatten()
        .map(|declarations| JsString::from(declarations.as_str()).into())
        .ok_or_else(|| js_error(format!("nothing is named `{name}`")))
}

fn console_line(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    check_memory()?;
    let line = args
        .iter()
        .map(|arg| match arg.as_string() {
            Some(text) => text.to_std_string_escaped(),
            None => arg
                .as_object()
                .and_then(|object| vfd::logged(&object, context))
                .unwrap_or_else(|| arg.display().to_string()),
        })
        .collect::<Vec<_>>()
        .join(" ");
    with_state(|state| {
        let bytes = state.log_bytes.saturating_add(line.len());
        if bytes <= state.limits.max_log_bytes {
            state.log_bytes = bytes;
            state.logs.push(line);
        }
    });
    Ok(JsValue::undefined())
}

/// `print(name, value)`: keeps `value` as an output of the input. It
/// returns `undefined`, so an input that ends with a print does not echo
/// the value a second time. A print that would take the outputs over
/// [`Limits::max_result_bytes`] throws and keeps nothing.
fn print(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    check_memory()?;
    let Some(name) = args.first().and_then(JsValue::as_string) else {
        return Err(js_error("print takes a name and a value"));
    };
    let name = name.to_std_string_escaped();
    let value = args.get(1).cloned().unwrap_or_default();
    let json = match convert::to_json(&value, Mode::Output, context) {
        Ok(json) => json.unwrap_or(Value::Null),
        Err(error) => {
            return Err(js_error(format!(
                "the value of `{name}` is not JSON: {}",
                thrown_message(&error)
            )));
        }
    };
    let size = serde_json::to_vec(&json)
        .map_or(usize::MAX, |bytes| bytes.len())
        .saturating_add(name.len());
    let kept = with_state(|state| {
        let fits = state.count_output(size);
        if fits {
            state.outputs.push(Output { name, value: json });
        }
        fits
    })
    .unwrap_or(false);
    if !kept {
        return Err(js_error("the output limit is reached"));
    }
    Ok(JsValue::undefined())
}

/// `show(name, file, { title_card })`: keeps the picture in `file` for who
/// reads the result. A file that is no picture, one past
/// [`Limits::max_pictures`] and one whose name would take the outputs over
/// [`Limits::max_result_bytes`] throw and keep nothing. Reading the file is
/// a host call.
fn show(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    check_memory()?;
    let name = args.first().and_then(JsValue::as_string);
    let file = args
        .get(1)
        .and_then(JsValue::as_object)
        .and_then(|object| vfd::of(&object));
    let (Some(name), Some((path, false))) = (name, file) else {
        return Err(js_error("show takes a name and a FileVFD"));
    };
    let name = name.to_std_string_escaped();
    let title_card = match args.get(2).and_then(JsValue::as_object) {
        Some(options) => options
            .get(JsString::from("title_card"), context)?
            .to_boolean(),
        None => false,
    };
    let full = with_state(|state| state.pictures_shown >= state.limits.max_pictures);
    if full.unwrap_or(true) {
        return Err(js_error("no more pictures can be shown in this reply"));
    }
    let files = files()?;
    let body = block_on(|| files.read(&path, picture::MAX_FILE_BYTES))?;
    // The picture is the reader's, not the script's to hold.
    let body = memory::paused(|| picture::prepare(body, title_card.then_some(path.as_str())))
        .map_err(|error| js_error(error.message))?;
    let picture = Picture { name, path, body };
    let rejected = with_state(|state| {
        let size = picture.name.len().saturating_add(picture.path.len());
        if !state.count_output(size) {
            return Some(picture);
        }
        state.pictures_shown = state.pictures_shown.saturating_add(1);
        state.pictures.push(picture);
        None
    })
    .flatten();
    if let Some(Picture { body, .. }) = rejected {
        memory::release(body);
        return Err(js_error("the output limit is reached"));
    }
    Ok(JsValue::undefined())
}

fn eval(repl: &mut Repl, code: &str, limits: &Limits) -> EvalOutput {
    if code.len() > limits.max_code_bytes {
        return EvalOutput {
            result: Err(ScriptError::Limit("code size")),
            outputs: Vec::new(),
            pictures: Vec::new(),
            logs: Vec::new(),
        };
    }
    with_state(|state| {
        state.logs.clear();
        state.log_bytes = 0;
        state.outputs.clear();
        state.output_bytes = 0;
        state.pictures.clear();
        state.host_calls = 0;
    });
    let Repl { context, scope } = repl;
    let source = JsString::from(format!("{code}\n{SCOPE}").as_str());
    let handoff = ObjectInitializer::new(context).build();
    let result = scope.call(
        &JsValue::undefined(),
        &[source.into(), handoff.clone().into()],
        context,
    );
    if let Some(next) = handoff
        .get(JsString::from("next"), context)
        .ok()
        .and_then(|next| next.as_callable())
    {
        *scope = next;
    }
    // Run promise jobs a script may have queued.
    let _ = context.run_jobs();
    let (outputs, output_bytes, pictures, logs) = with_state(|state| {
        (
            std::mem::take(&mut state.outputs),
            state.output_bytes,
            std::mem::take(&mut state.pictures),
            std::mem::take(&mut state.logs),
        )
    })
    .unwrap_or_default();
    let result = result.map_err(script_error).and_then(|value| {
        let value = match convert::to_json(&value, Mode::Output, context) {
            Ok(value) => value.unwrap_or(Value::Null),
            Err(error) => {
                return Err(ScriptError::Thrown(format!(
                    "the result is not JSON: {}",
                    thrown_message(&error)
                )));
            }
        };
        let size = serde_json::to_vec(&value).map_or(usize::MAX, |bytes| bytes.len());
        if size > limits.max_result_bytes.saturating_sub(output_bytes) {
            return Err(ScriptError::Limit("result size"));
        }
        Ok(value)
    });
    EvalOutput {
        result,
        outputs,
        pictures,
        logs,
    }
}

fn script_error(error: JsError) -> ScriptError {
    match error.as_engine() {
        Some(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration)) => {
            ScriptError::Limit("loop iterations")
        }
        Some(EngineError::RuntimeLimit(_)) => ScriptError::Limit("recursion"),
        // The memory check's own is told apart by `memory_outcome`.
        _ => ScriptError::Thrown(thrown_message(&error)),
    }
}

/// The text of a thrown error without [`SCOPE`]'s frame and the position in
/// it, which are not in the input.
fn thrown_message(error: &JsError) -> String {
    // The error, then one "\n    at <frame>" per frame, innermost first.
    let text = error.to_string();
    let mut parts = text.split("\n    at ");
    let mut message = parts.next().unwrap_or_default().to_owned();
    let mut frames = Vec::new();
    for frame in parts {
        match frame.strip_prefix(SCOPE_FRAME) {
            Some(position) => {
                if let Some(rest) = message.strip_suffix(position) {
                    message = rest.trim_end().to_owned();
                }
            }
            None => frames.push(frame),
        }
    }
    for frame in frames {
        message.push_str("\n    at ");
        message.push_str(frame);
    }
    message
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;

    use bytes::Bytes;
    use serde_json::json;

    use super::*;
    use crate::files::{Child, FileFuture, Node};
    use crate::host::{HostError, HostFuture, HostObject, MethodSpec, api_index};

    #[derive(schemars::JsonSchema)]
    #[allow(dead_code)]
    struct Say {
        x: String,
    }

    struct Echo;

    impl HostObject for Echo {
        fn name(&self) -> &'static str {
            "echo"
        }
        fn description(&self) -> &'static str {
            "Echoes"
        }
        fn methods(&self) -> Vec<MethodSpec> {
            vec![
                MethodSpec {
                    name: "say",
                    description: "Says x",
                    input: Some(ai_toolset::TypeSpec::input::<Say>()),
                    output: None,
                },
                MethodSpec {
                    name: "fail",
                    description: "Fails",
                    input: None,
                    output: None,
                },
            ]
        }
        fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
            Box::pin(async move {
                match method {
                    "say" => Ok(json!({ "said": args.into_iter().next().unwrap_or(Value::Null) })),
                    _ => Err(HostError::new("nope")),
                }
            })
        }
    }

    /// Files in memory under two mounts: `/m`, whose files can be sent,
    /// and `/ro`, whose cannot.
    #[derive(Default)]
    pub(crate) struct Disk {
        files: Mutex<BTreeMap<String, Vec<u8>>>,
        dirs: Mutex<BTreeSet<String>>,
    }

    impl Disk {
        pub(crate) fn files(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Vec<u8>>> {
            self.files.lock().unwrap()
        }

        fn is_dir(&self, path: &str) -> bool {
            path == "/m"
                || path == "/ro"
                || self.dirs.lock().unwrap().contains(path)
                || self
                    .files()
                    .keys()
                    .any(|file| file.starts_with(&format!("{path}/")))
        }
    }

    impl FileSystem for Disk {
        fn canonical(&self, path: &str, directory: bool) -> Result<String, HostError> {
            let path = path.strip_suffix('/').unwrap_or(path);
            if !(path == "/m"
                || path.starts_with("/m/")
                || path == "/ro"
                || path.starts_with("/ro/"))
                || path.contains("..")
            {
                return Err(HostError::new("outside"));
            }
            if !directory && (path == "/m" || path == "/ro") {
                return Err(HostError::new("a file path is needed"));
            }
            Ok(path.to_owned())
        }

        fn can_send(&self, path: &str) -> bool {
            path.starts_with("/m")
        }

        fn send(&self, path: &str, directory: bool) -> Result<Value, HostError> {
            if !self.can_send(path) {
                return Err(HostError::new("cannot be sent"));
            }
            Ok(json!({ "path": path, "directory": directory }))
        }

        fn stat<'a>(&'a self, path: &'a str) -> FileFuture<'a, Option<Node>> {
            Box::pin(async move {
                if let Some(body) = self.files().get(path) {
                    return Ok(Some(Node::File {
                        size_bytes: body.len() as u64,
                        modified: "2026-01-01T00:00:00Z".to_owned(),
                    }));
                }
                Ok(self.is_dir(path).then_some(Node::Directory))
            })
        }

        fn make_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, ()> {
            Box::pin(async move {
                if self.files().contains_key(path) {
                    return Err(HostError::new("that path is a file"));
                }
                self.dirs.lock().unwrap().insert(path.to_owned());
                Ok(())
            })
        }

        fn list<'a>(&'a self, path: &'a str) -> FileFuture<'a, Vec<Child>> {
            Box::pin(async move {
                let prefix = format!("{path}/");
                let mut children = BTreeMap::new();
                let dirs = self.dirs.lock().unwrap().clone();
                for (entry, directory) in self
                    .files()
                    .keys()
                    .map(|file| (file.clone(), false))
                    .chain(dirs.into_iter().map(|dir| (dir, true)))
                {
                    if let Some(rest) = entry.strip_prefix(&prefix) {
                        match rest.split_once('/') {
                            Some((name, _)) => children.insert(format!("{prefix}{name}"), true),
                            None => children.insert(entry.clone(), directory),
                        };
                    }
                }
                Ok(children
                    .into_iter()
                    .map(|(path, directory)| Child { path, directory })
                    .collect())
            })
        }

        fn read<'a>(&'a self, path: &'a str, max_bytes: u64) -> FileFuture<'a, Bytes> {
            Box::pin(async move {
                let body = self
                    .files()
                    .get(path)
                    .cloned()
                    .ok_or_else(|| HostError::new("no such file"))?;
                if body.len() as u64 > max_bytes {
                    return Err(HostError::new("past the memory"));
                }
                Ok(Bytes::from(body))
            })
        }

        fn write<'a>(&'a self, path: &'a str, body: Bytes) -> FileFuture<'a, ()> {
            Box::pin(async move {
                self.files().insert(path.to_owned(), body.to_vec());
                Ok(())
            })
        }

        fn copy<'a>(&'a self, from: &'a str, to: &'a str) -> FileFuture<'a, ()> {
            Box::pin(async move {
                let body = self
                    .files()
                    .get(from)
                    .cloned()
                    .ok_or_else(|| HostError::new("no such file"))?;
                self.files().insert(to.to_owned(), body);
                Ok(())
            })
        }

        fn remove<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool> {
            Box::pin(async move { Ok(self.files().remove(path).is_some()) })
        }

        fn grant<'a>(&'a self, _: &'a str, _: bool, write: bool) -> FileFuture<'a, String> {
            Box::pin(async move { Ok(if write { "grt_w" } else { "grt_r" }.to_owned()) })
        }
    }

    fn session() -> ScriptSession {
        session_with(Limits::default())
    }

    fn globals() -> Globals {
        Globals {
            hosts: vec![Arc::new(Echo)],
            files: Some(Arc::new(Disk::default())),
            ..Globals::default()
        }
    }

    fn session_with(limits: Limits) -> ScriptSession {
        let Ok(session) =
            ScriptSession::spawn(globals(), limits, tokio::runtime::Handle::current())
        else {
            unreachable!("spawning the thread failed")
        };
        session
    }

    pub(crate) async fn run(session: &ScriptSession, code: &str) -> EvalOutput {
        match session.eval(code.into()).await {
            Ok(output) => output,
            Err(error) => unreachable!("{code}: {error}"),
        }
    }

    pub(crate) async fn value(session: &ScriptSession, code: &str) -> Value {
        match run(session, code).await.result {
            Ok(value) => value,
            Err(error) => unreachable!("{code}: {error}"),
        }
    }

    fn output(name: &str, value: Value) -> Output {
        Output {
            name: name.to_owned(),
            value,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn globals_persist_between_evals() {
        let session = session();
        value(&session, "var n = 1").await;
        assert_eq!(value(&session, "n + 1").await, json!(2));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_later_input_may_declare_a_name_again() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "const x = 1; let n = 0; const inc = () => ++n; class C {}; x"
            )
            .await,
            json!(1)
        );
        // `inc` shares `n` with the later input that assigns it.
        assert_eq!(
            value(&session, "const x = 2; class C {}; n = 10; inc(); x + n").await,
            json!(13)
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failed_input_keeps_what_the_session_declared() {
        let session = session();
        value(&session, "const k = 1").await;
        let unparsed = run(&session, "syntax error (").await;
        assert!(
            matches!(unparsed.result, Err(ScriptError::Thrown(_))),
            "{unparsed:?}"
        );
        let thrown = run(&session, "let a = 2; throw new Error('boom')").await;
        assert!(
            matches!(thrown.result, Err(ScriptError::Thrown(_))),
            "{thrown:?}"
        );
        assert_eq!(value(&session, "k + a").await, json!(3));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn prints_are_kept_in_order_even_when_the_input_throws() {
        let session = session();
        let output = run(
            &session,
            "print('g', echo.say(1)); print('g', 2); console.log('before');\n\
             throw new Error('boom')",
        )
        .await;
        assert_eq!(
            output.outputs,
            vec![
                self::output("g", json!({ "said": 1 })),
                self::output("g", json!(2)),
            ]
        );
        assert_eq!(output.logs, vec!["before".to_owned()]);
        let Err(ScriptError::Thrown(message)) = output.result else {
            unreachable!("the input throws: {output:?}")
        };
        // Only positions in the input are shown.
        assert_eq!(message.lines().next(), Some("Error: boom"), "{message}");
        assert!(!message.contains("__repl"), "{message}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_print_at_the_end_counts_its_value_once() {
        let session = session_with(Limits {
            max_result_bytes: 64,
            ..Limits::default()
        });
        // Over half the limit, so twice would not fit.
        let output = run(&session, "print('a', 'x'.repeat(40))").await;
        assert_eq!(
            output.outputs,
            vec![self::output("a", json!("x".repeat(40)))]
        );
        assert_eq!(output.result, Ok(Value::Null));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_print_over_the_limit_throws_and_keeps_nothing() {
        let session = session_with(Limits {
            max_result_bytes: 64,
            ..Limits::default()
        });
        let output = run(
            &session,
            "print('a', 'x'.repeat(4)); \
             try { print('b', 'x'.repeat(100)) } catch (e) { e.message }",
        )
        .await;
        assert_eq!(output.outputs, vec![self::output("a", json!("xxxx"))]);
        assert_eq!(output.result, Ok(json!("the output limit is reached")));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn host_call_round_trips_json() {
        let session = session();
        assert_eq!(
            value(&session, "echo.say({a:[1,2]})").await,
            json!({"said": {"a": [1, 2]}})
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn host_error_is_catchable() {
        let session = session();
        assert_eq!(
            value(&session, "try { echo.fail() } catch (e) { e.message }").await,
            json!("nope")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn endless_loop_hits_the_limit() {
        let session = session();
        let result = run(&session, "while(true){}").await.result;
        assert!(
            matches!(result, Err(ScriptError::Limit("loop iterations"))),
            "{result:?}"
        );
        assert_eq!(value(&session, "1").await, json!(1));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn has_no_ambient_capabilities() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "[typeof require, typeof fetch, typeof process, typeof Deno].join()"
            )
            .await,
            json!("undefined,undefined,undefined,undefined")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn console_lines_are_captured() {
        let session = session();
        let output = run(&session, "console.log('a', 1); console.error('b'); 3").await;
        assert_eq!(output.logs, vec!["a 1".to_owned(), "b".to_owned()]);
        assert_eq!(output.result, Ok(json!(3)));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn describe_declares_an_object_or_one_method() {
        let session = session();
        let say = "  /** Says x */\n  say(input: Say): unknown;\n";
        assert_eq!(
            value(&session, "describe('echo.say', 0)").await,
            json!(format!(
                "declare const echo: {{\n{say}}};\n\n// Not declared: Say. \
                 describe(\"echo.say\", 1) declares them.\n"
            ))
        );
        let whole = format!(
            "/** Echoes */\ndeclare const echo: {{\n{say}  /** Fails */\n  fail(): unknown;\n}};\n\
             \ninterface Say {{\n  x: string;\n}}\n"
        );
        // One level of types is the default.
        for code in [
            "describe('echo')",
            "describe('echo', 1)",
            "describe('echo', Infinity)",
        ] {
            assert_eq!(value(&session, code).await, json!(whole), "{code}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn describe_throws_for_a_name_nothing_has() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "['echo.nope', 'nope', 'FileVFD.nope', undefined].map(name => { \
                     try { describe(name) } catch (e) { return e.message } \
                 }).concat([-1, NaN, 'all'].map(depth => { \
                     try { describe('echo', depth) } catch (e) { return e.message } \
                 }))"
            )
            .await,
            json!([
                "nothing is named `echo.nope`",
                "nothing is named `nope`",
                "nothing is named `FileVFD.nope`",
                "describe takes the name of an object or of one of its methods",
                "describe's depth is a number from 0",
                "describe's depth is a number from 0",
                "describe's depth is a number from 0",
            ])
        );
    }

    #[test]
    fn the_index_declares_each_objects_calls_without_their_types() {
        let globals = globals();
        let index = api_index(&globals);
        assert!(
            index.starts_with(
                "/** Echoes */\ndeclare const echo: {\n  say(input: Say): unknown;\n  \
                 fail(): unknown;\n};\n"
            ),
            "{index}"
        );
        assert!(
            index.contains("\ndeclare class FileVFD extends VirtualFileDescriptor {\n"),
            "{index}"
        );
        assert!(!index.contains("interface"), "{index}");
        let hosts_only = Globals {
            files: None,
            ..globals
        };
        assert!(!api_index(&hosts_only).contains("class"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn describe_declares_a_class_or_one_member() {
        let session = session();
        assert_eq!(
            value(&session, "describe('DirectoryVFD.file')").await,
            json!(
                "declare class DirectoryVFD extends VirtualFileDescriptor {\n  \
                 /** The file `name` in it; nothing is looked up. */\n  \
                 file(name: string): FileVFD;\n}\n"
            )
        );
        // Every method the class has is declared, and no other.
        assert_eq!(
            value(
                &session,
                "[FileVFD, DirectoryVFD].map(type => { \
                     const declared = describe(type.name).split('\\n') \
                         .map(line => /^  (\\w+)\\(/.exec(line)).filter(Boolean).map(m => m[1]); \
                     return Object.getOwnPropertyNames(type.prototype).sort().join() \
                         === declared.sort().join() \
                 })"
            )
            .await,
            json!([true, true])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn vfds_reach_the_file_system() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "const out = new DirectoryVFD('/m/out/'); \
                 const note = out.write('a.txt', 'hi'); \
                 out.dir('sub').write('b.bin', new Uint8Array([1, 2, 255])); \
                 const copy = note.copyTo(new DirectoryVFD('/m/kept')); \
                 [note instanceof FileVFD, note instanceof VirtualFileDescriptor, \
                  out instanceof DirectoryVFD, note.path, note.canSend, \
                  new FileVFD('/ro/x').canSend, note.readText(), \
                  Array.from(out.file('sub').path === '/m/out/sub' && new FileVFD('/m/out/sub/b.bin', { create: false }).read()), \
                  out.list().map(v => [v.path, v instanceof DirectoryVFD]), \
                  copy.path, copy.stat().size_bytes, note.remove(), note.remove(), \
                  out.grantWrite()]"
            )
            .await,
            json!([
                true, true, true, "/m/out/a.txt", true, false, "hi", [1, 2, 255],
                [["/m/out/a.txt", false], ["/m/out/sub", true]],
                "/m/kept/a.txt", 2, true, false, "grt_w",
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_vfd_is_only_what_a_constructor_checked() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "[() => Object.create(FileVFD.prototype).read(), \
                  () => FileVFD.prototype.read.call(new DirectoryVFD('/m/d')), \
                  () => new VirtualFileDescriptor('/m/x'), \
                  () => new FileVFD('/m/missing', { create: false }), \
                  () => new DirectoryVFD('/m/missing', { create: false }), \
                  () => new FileVFD('/m'), \
                  () => new FileVFD('/etc/passwd'), \
                 ].map(f => { try { f(); return 'built' } catch (e) { return e.message } })"
            )
            .await,
            json!([
                "not a FileVFD",
                "not a FileVFD",
                "VirtualFileDescriptor is not built itself: build a FileVFD or a DirectoryVFD",
                "no such file",
                "no such directory",
                "a file path is needed",
                "outside",
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_host_call_is_handed_vfds_and_never_a_forged_one() {
        let session = session();
        assert_eq!(
            value(&session, "echo.say({ into: new DirectoryVFD('/m/out') })").await,
            json!({ "said": { "into": { "$vfd": { "path": "/m/out", "directory": true } } } })
        );
        assert_eq!(
            value(
                &session,
                "[() => echo.say({ into: { '$vfd': { path: '/m/out' } } }), \
                  () => echo.say({ f: () => 1 }), \
                  () => echo.say({ into: new DirectoryVFD('/ro/x') })] \
                 .map(f => { try { f(); return 'passed' } catch (e) { return e.message } })"
            )
            .await,
            json!([
                "`$vfd` is reserved for VFDs",
                "a function cannot be passed to a host call",
                "cannot be sent",
            ])
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn vfds_and_bytes_are_shown_short() {
        let session = session();
        let output = run(
            &session,
            "const f = new FileVFD('/m/a'); f.write('xyz'); \
             print('f', f); console.log(f.read()); f.read()",
        )
        .await;
        assert_eq!(
            output.outputs,
            vec![self::output(
                "f",
                json!({ "path": "/m/a", "kind": "file", "canSend": true })
            )]
        );
        assert_eq!(output.logs, vec!["<3 bytes>".to_owned()]);
        assert_eq!(output.result, Ok(json!("<3 bytes>")));
    }

    /// A session whose reader sees pictures, with `/m/a.png` (32 by 16,
    /// red) and the text `/m/b.jpg`.
    fn session_with_pictures(limits: Limits) -> ScriptSession {
        let disk = Disk::default();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(32, 16, image::Rgb([255, 0, 0]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        disk.files().insert("/m/a.png".into(), png.into_inner());
        disk.files().insert("/m/b.jpg".into(), b"text".to_vec());
        let globals = Globals {
            files: Some(Arc::new(disk)),
            pictures: true,
            ..Globals::default()
        };
        ScriptSession::spawn(globals, limits, tokio::runtime::Handle::current()).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn shown_pictures_are_in_the_result_in_order() {
        let session = session_with_pictures(Limits::default());
        let output = run(
            &session,
            "const f = new FileVFD('/m/a.png'); \
             show('plain', f); show('carded', f, { title_card: true })",
        )
        .await;
        assert_eq!(output.result, Ok(Value::Null));
        let [plain, carded] = output.pictures.as_slice() else {
            unreachable!("two are shown: {output:?}")
        };
        assert_eq!(
            (plain.name.as_str(), plain.path.as_str()),
            ("plain", "/m/a.png")
        );
        assert_eq!(carded.name, "carded");
        let corner = |picture: &Picture| {
            let image = image::load_from_memory(&picture.body).unwrap().into_rgb8();
            assert_eq!(image.dimensions(), (32, 16));
            image.get_pixel(1, 1).0[0]
        };
        assert_eq!(corner(plain), 255);
        assert!(corner(carded) < 64);
        // The next input starts without them.
        assert_eq!(run(&session, "1").await.pictures, Vec::new());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn what_cannot_be_shown_throws_and_is_left_out() {
        let session = session_with_pictures(Limits {
            max_pictures: 2,
            ..Limits::default()
        });
        let output = run(
            &session,
            "const f = new FileVFD('/m/a.png'); \
             [() => show('text', new FileVFD('/m/b.jpg')), \
              () => show('missing', new FileVFD('/m/c.png')), \
              () => show('directory', new DirectoryVFD('/m/d')), \
              () => show('path', '/m/a.png'), \
              () => show(f), \
              () => show('x'.repeat(65 * 1024), f), \
              () => show('one', f)] \
             .map(g => { try { g(); return 'shown' } catch (e) { return e.message } })",
        )
        .await;
        assert_eq!(
            output.result,
            Ok(json!([
                "the file is no picture that can be shown: JPEG, PNG, GIF or WebP",
                "no such file",
                "show takes a name and a FileVFD",
                "show takes a name and a FileVFD",
                "show takes a name and a FileVFD",
                "the output limit is reached",
                "shown",
            ]))
        );
        let names: Vec<&str> = output.pictures.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["one"]);
        // The limit is the session's, not the input's.
        assert_eq!(
            value(
                &session,
                "show('two', f); try { show('three', f) } catch (e) { e.message }"
            )
            .await,
            json!("no more pictures can be shown in this reply")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_a_reader_of_pictures_is_offered_show() {
        let blind = session();
        assert_eq!(
            value(
                &blind,
                "[typeof show, (() => { try { describe('show') } catch (e) { return e.message } })()]"
            )
            .await,
            json!(["undefined", "nothing is named `show`"])
        );
        assert!(!api_index(&globals()).contains("function show("));

        let globals = Globals {
            pictures: true,
            ..globals()
        };
        let index = api_index(&globals);
        let described = value(
            &session_with_pictures(Limits::default()),
            "describe('show')",
        )
        .await;
        let declaration = "\ndeclare function show(name: string, file: FileVFD, \
                           options?: { title_card?: boolean }): void;\n";
        assert!(described.as_str().unwrap().ends_with(declaration));
        assert!(index.ends_with(described.as_str().unwrap()), "{index}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn memory_is_refused_past_the_limit() {
        let session = session_with(Limits {
            max_memory_bytes: 64 * 1024 * 1024,
            ..Limits::default()
        });
        // A buffer is refused before it is allocated, and the error is
        // catchable.
        assert_eq!(
            value(
                &session,
                "try { new Uint8Array(100 * 1024 * 1024); 'allocated' } catch (e) { e.name }"
            )
            .await,
            json!("RangeError")
        );
        // A read that would not fit is refused before it is made.
        assert_eq!(
            value(
                &session,
                "const big = new FileVFD('/m/big'); big.write(new Uint8Array(40 * 1024 * 1024)); \
                 const held = big.read(); \
                 try { big.read(); 'read' } catch (e) { e.message }"
            )
            .await,
            json!("past the memory")
        );
        // A native call past the limit stops the input, uncatchably. Whether
        // the session still holds too much once the input unwound depends
        // on what the engine keeps of the stopped frame.
        let stopped = run(
            &session,
            "try { const keep = []; \
                   for (let i = 0; i < 96; i++) keep.push('x'.repeat(1024).repeat(1024) + i); \
                   print('n', 1) } \
             catch (e) { 'caught' }",
        )
        .await;
        assert!(
            matches!(
                stopped.result,
                Err(ScriptError::Limit("memory") | ScriptError::OutOfMemory)
            ),
            "{stopped:?}"
        );
        assert_eq!(value(&session, "1 + 1").await, json!(2));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_input_over_the_limit_resets_the_session() {
        let session = session_with(Limits {
            max_memory_bytes: 64 * 1024 * 1024,
            ..Limits::default()
        });
        value(&session, "var kept = 1").await;
        let over = run(
            &session,
            "var keep = []; for (let i = 0; i < 96; i++) keep.push('x'.repeat(1024).repeat(1024) + i); 1",
        )
        .await;
        assert_eq!(over.result, Err(ScriptError::OutOfMemory));
        assert_eq!(value(&session, "typeof kept").await, json!("undefined"));
    }
}
