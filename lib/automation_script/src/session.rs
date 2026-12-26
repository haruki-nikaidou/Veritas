//! A script session: one thread owning one boa `Context`, run as a REPL.
//!
//! Each input is the body of an async function ([`Input`]), called in the
//! scope of the previous input. The session's thread is the script's event
//! loop: it runs the input until it waits, settles the Promise of a host
//! call that ended ([`calls`]), runs what waited for it ([`Jobs`]), and
//! answers once the input has settled and none of its calls is in flight.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    sync::mpsc,
    time::{Duration, Instant},
};

use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, Source,
    builtins::promise::{OperationType, Promise, PromiseState},
    context::{ContextBuilder, HostHooks},
    error::{EngineError, PanicError, RuntimeLimitError},
    gc,
    object::{ObjectInitializer, builtins::JsPromise},
    property::Attribute,
};
use bytes::Bytes;
use serde_json::Value;
use tokio::sync::oneshot;
use tracing::Span;

use crate::calls::{self, Calls, promised, start};
use crate::convert::{self, Mode};
use crate::files::{FileSystem, SHOW};
use crate::host::{Globals, describe};
use crate::input::{self, Input, SCOPE};
use crate::jobs::Jobs;
use crate::namespace::{self, Namespace};
use crate::picture::{self, Picture};
use crate::{memory, vfd};

/// How long after [`Limits::eval_timeout`] an input's caller gives up. The
/// session stops an input itself where it calls the host or waits, so only
/// one that computes without end is still running then.
const GRACE: Duration = Duration::from_secs(5);

/// What one session may use.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Loop iterations per loop.
    pub loop_iterations: u64,
    /// Depth of recursive calls.
    pub recursion: usize,
    /// Host calls in one `eval`, the VFD methods' included.
    pub host_calls_per_eval: u32,
    /// Host calls in flight at once; one more waits for a place.
    pub parallel_host_calls: usize,
    /// Time one host call may take.
    pub host_call_timeout: Duration,
    /// Time one `eval` may take: past it the input starts no host call and
    /// waits for none.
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
            parallel_host_calls: 16,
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
    /// The input's value: that of its last expression, awaited when it is a
    /// Promise (`null` for `undefined`), or why the input failed.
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
    /// An uncaught exception, a syntax error, or a rejected Promise that
    /// nothing handled.
    #[error("{0}")]
    Thrown(String),
    /// A limit was hit: "loop iterations", "recursion", "code size",
    /// "result size", "time" (the input was stopped, and the host calls it
    /// had in flight), or "memory" (the input was stopped). The session
    /// kept what earlier inputs declared.
    #[error("limit exceeded: {0}")]
    Limit(&'static str),
    /// The input neither ended nor waits for a host call. The engine drops
    /// what a script cannot catch when it is raised after an `await`, so
    /// the loop and recursion limits end here too.
    #[error(
        "the script never ended: it awaits a Promise that nothing settles, or it passed the loop \
         or recursion limit after an await"
    )]
    Stalled,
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
    /// The input ran past its time without calling the host or waiting,
    /// where the session would have stopped it.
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
    /// How long an input's answer is waited for.
    answer_within: Duration,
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
            answer_within: limits.eval_timeout.saturating_add(GRACE),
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
            Ok(()) => match tokio::time::timeout(self.answer_within, answer).await {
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
            Err(ScriptError::Stalled) => "stalled",
            Err(ScriptError::OutOfMemory) => "out_of_memory",
        },
        Err(SessionError::Timeout) => "timeout",
        Err(SessionError::Closed) => "closed",
    }
}

pub(crate) struct State {
    globals: Globals,
    methods: Vec<Vec<&'static str>>,
    pub(crate) runtime: tokio::runtime::Handle,
    pub(crate) limits: Limits,
    logs: Vec<String>,
    log_bytes: usize,
    outputs: Vec<Output>,
    output_bytes: usize,
    pictures: Vec<Picture>,
    /// How many pictures the session showed, those of earlier inputs too.
    pictures_shown: usize,
    pub(crate) calls: Calls,
    /// A native call found the memory full and stopped the input.
    out_of_memory: bool,
    /// The running input's span, none between inputs.
    pub(crate) span: Span,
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

/// `f` on the session's state; `None` outside a session's thread. `f` must
/// not run the engine, whose natives read the state themselves.
pub(crate) fn with_state<T>(f: impl FnOnce(&mut State) -> T) -> Option<T> {
    STATE.with_borrow_mut(|state| state.as_mut().map(f))
}

/// One context, the scope of its next input, and its job queue.
struct Repl {
    context: Context,
    scope: JsObject,
    jobs: Rc<Jobs>,
}

impl Repl {
    /// A fresh context with the session's globals; `None`, logged, when it
    /// cannot be made.
    fn start(globals: &Globals, limits: &Limits) -> Option<Self> {
        let jobs = Rc::new(Jobs::default());
        let mut context = match ContextBuilder::new()
            .host_hooks(Rc::new(Hooks))
            .job_executor(jobs.clone())
            .build()
        {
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
            Ok(Some(scope)) => Some(Self {
                context,
                scope,
                jobs,
            }),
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
/// left, and a rejected Promise nothing handles is kept for the input's end.
struct Hooks;

impl HostHooks for Hooks {
    fn max_buffer_size(&self, _: &mut Context) -> u64 {
        u64::try_from(free_memory()).unwrap_or(u64::MAX)
    }

    fn promise_rejection_tracker(
        &self,
        promise: &JsObject<Promise>,
        operation: OperationType,
        _: &mut Context,
    ) {
        let promise = promise.clone().upcast();
        match operation {
            OperationType::Reject => calls::rejected(promise),
            OperationType::Handle => calls::handled(&promise),
        }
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
            calls: Calls::new(),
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

/// A method of a host object: the Promise of what the host answers.
fn call_host(
    host_index: usize,
    method_index: usize,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    check_memory()?;
    promised(context, |context| {
        let mut json_args = Vec::with_capacity(args.len());
        for arg in args {
            json_args.push(convert::to_json(arg, Mode::Argument, context)?.unwrap_or(Value::Null));
        }
        let call = with_state(|state| {
            let host = Arc::clone(state.globals.hosts.get(host_index)?);
            let method = *state.methods.get(host_index)?.get(method_index)?;
            Some((host, method))
        })
        .flatten();
        let Some((host, method)) = call else {
            return Err(js_error("no such method"));
        };
        start(
            context,
            || {
                let args = json_args.clone();
                async move { host.call(method, args).await }
            },
            |value: &Value, context| JsValue::from_json(value, context),
        )
    })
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
                input::message(&error)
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

/// Why the session shows no further picture.
const NO_MORE_PICTURES: &str = "no more pictures can be shown in this reply";

/// `show(name, file, { title_card })`: the Promise of having kept the
/// picture in `file` for who reads the result. A file that is no picture,
/// one past [`Limits::max_pictures`] and one whose name would take the
/// outputs over [`Limits::max_result_bytes`] reject it and keep nothing.
/// Reading the file is a host call.
fn show(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    check_memory()?;
    promised(context, |context| {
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
            return Err(js_error(NO_MORE_PICTURES));
        }
        let files = files()?;
        let read = path.clone();
        start(
            context,
            || {
                let path = read.clone();
                async move { files.read(&path, picture::MAX_FILE_BYTES).await }
            },
            move |body: &Bytes, _| keep(name, path, body, title_card),
        )
    })
}

/// Keep the picture `body` of the file `path` as `name`, unless it is none
/// or one too many.
fn keep(name: String, path: String, body: &Bytes, title_card: bool) -> JsResult<JsValue> {
    // The picture is the reader's, not the script's to hold.
    let card = title_card.then_some(path.as_str());
    let body = memory::paused(|| picture::prepare(body.clone(), card))
        .map_err(|error| js_error(memory::adopt(error.message)))?;
    let picture = Picture { name, path, body };
    let refused = with_state(|state| {
        // Others may have been shown while this one was read.
        if state.pictures_shown >= state.limits.max_pictures {
            return Some((picture, NO_MORE_PICTURES));
        }
        let size = picture.name.len().saturating_add(picture.path.len());
        if !state.count_output(size) {
            return Some((picture, "the output limit is reached"));
        }
        state.pictures_shown = state.pictures_shown.saturating_add(1);
        state.pictures.push(picture);
        None
    })
    .flatten();
    if let Some((Picture { body, .. }, why)) = refused {
        memory::release(body);
        return Err(js_error(why));
    }
    Ok(JsValue::undefined())
}

/// An input that ended before it ran.
fn failed(error: ScriptError) -> EvalOutput {
    EvalOutput {
        result: Err(error),
        outputs: Vec::new(),
        pictures: Vec::new(),
        logs: Vec::new(),
    }
}

fn eval(repl: &mut Repl, code: &str, limits: &Limits) -> EvalOutput {
    if code.len() > limits.max_code_bytes {
        return failed(ScriptError::Limit("code size"));
    }
    let now = Instant::now();
    let deadline = now.checked_add(limits.eval_timeout).unwrap_or(now);
    with_state(|state| {
        state.logs.clear();
        state.log_bytes = 0;
        state.outputs.clear();
        state.output_bytes = 0;
        state.pictures.clear();
        state.calls.begin(deadline);
    });
    let input = match Input::parse(code) {
        Ok(input) => input,
        Err(error) => return failed(ScriptError::Thrown(error)),
    };
    let Repl {
        context,
        scope,
        jobs,
    } = repl;
    let handoff = ObjectInitializer::new(context).build();
    let source = JsString::from(input.source.as_str());
    let called = scope.call(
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
    let ended = called
        .map_err(|error| script_error(&input, &error))
        .and_then(|body| run_to_end(context, &input, &body));
    // Nothing of an input that was stopped goes on in the next one.
    calls::abort();
    jobs.clear();
    let unhandled = with_state(|state| state.calls.take_unhandled());
    drop(unhandled);
    let ended = match with_state(|state| state.calls.timed_out()) {
        Some(true) => Err(ScriptError::Limit("time")),
        _ => ended,
    };
    let (outputs, output_bytes, pictures, logs) = with_state(|state| {
        (
            std::mem::take(&mut state.outputs),
            state.output_bytes,
            std::mem::take(&mut state.pictures),
            std::mem::take(&mut state.logs),
        )
    })
    .unwrap_or_default();
    let result = ended.and_then(|value| {
        let value = match convert::to_json(&value, Mode::Output, context) {
            Ok(value) => value.unwrap_or(Value::Null),
            Err(error) => {
                return Err(ScriptError::Thrown(format!(
                    "the result is not JSON: {}",
                    input::message(&error)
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

/// Run the input whose body answered `body`, the Promise of its value, to
/// its end: until nothing of it is queued and none of its host calls is in
/// flight, or its time is over. Its value, or why it has none.
fn run_to_end(
    context: &mut Context,
    input: &Input,
    body: &JsValue,
) -> Result<JsValue, ScriptError> {
    let Some(promise) = body
        .as_object()
        .and_then(|object| JsPromise::from_object(object).ok())
    else {
        return Ok(body.clone());
    };
    loop {
        context
            .run_jobs()
            .map_err(|error| script_error(input, &error))?;
        if calls::in_flight() == 0 {
            break;
        }
        match calls::settle_one(context) {
            Ok(true) => {}
            // The input's time is over.
            Ok(false) => break,
            Err(error) => return Err(script_error(input, &error)),
        }
    }
    match promise.state() {
        PromiseState::Fulfilled(value) => {
            // A call the script did not await may have failed unseen.
            let unhandled = with_state(|state| state.calls.take_unhandled()).unwrap_or_default();
            let reason = unhandled.into_iter().find_map(|promise| {
                match JsPromise::from_object(promise).ok()?.state() {
                    PromiseState::Rejected(reason) => Some(reason),
                    _ => None,
                }
            });
            match reason {
                Some(reason) => Err(ScriptError::Thrown(format!(
                    "{}\n    in a Promise the script did not await",
                    input.thrown_message(&JsError::from_opaque(reason))
                ))),
                None => Ok(value),
            }
        }
        PromiseState::Rejected(reason) => Err(ScriptError::Thrown(
            input.thrown_message(&JsError::from_opaque(reason)),
        )),
        PromiseState::Pending => Err(ScriptError::Stalled),
    }
}

fn script_error(input: &Input, error: &JsError) -> ScriptError {
    match error.as_engine() {
        Some(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration)) => {
            ScriptError::Limit("loop iterations")
        }
        Some(EngineError::RuntimeLimit(_)) => ScriptError::Limit("recursion"),
        // The memory check's own and the time's are told apart by what
        // stopped the input.
        _ => ScriptError::Thrown(input.thrown_message(error)),
    }
}

#[cfg(test)]
pub(crate) mod tests;
