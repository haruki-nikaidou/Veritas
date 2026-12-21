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

use std::{cell::RefCell, sync::Arc, sync::mpsc, time::Duration};

use boa_engine::{
    Context, JsError, JsNativeError, JsObject, JsResult, JsString, JsValue, NativeFunction, Source,
    error::{EngineError, RuntimeLimitError},
    object::ObjectInitializer,
    property::Attribute,
};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::host::{HostObject, describe};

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
    /// Host calls in one `eval`.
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
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            loop_iterations: 1_000_000,
            recursion: 128,
            host_calls_per_eval: 64,
            host_call_timeout: Duration::from_secs(15),
            eval_timeout: Duration::from_secs(60),
            max_code_bytes: 32 * 1024,
            max_result_bytes: 64 * 1024,
            max_log_bytes: 16 * 1024,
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
    /// The console lines the input wrote, up to where it ended.
    pub logs: Vec<String>,
}

/// Why an input failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ScriptError {
    /// An uncaught exception or a syntax error.
    #[error("{0}")]
    Thrown(String),
    /// A limit was hit: "loop iterations", "recursion", "code size" or "result size".
    #[error("limit exceeded: {0}")]
    Limit(&'static str),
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
    /// Starts the session's thread with `hosts` as globals.
    pub fn spawn(
        hosts: Vec<Arc<dyn HostObject>>,
        limits: Limits,
        runtime: tokio::runtime::Handle,
    ) -> std::io::Result<Self> {
        let (jobs, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("automation-script".into())
            .spawn(move || run(hosts, limits, runtime, &receiver))?;
        Ok(Self {
            jobs,
            eval_timeout: limits.eval_timeout,
        })
    }

    /// Runs `code` as the next input.
    pub async fn eval(&self, code: String) -> Result<EvalOutput, SessionError> {
        let (reply, answer) = oneshot::channel();
        self.jobs
            .send(Job { code, reply })
            .map_err(|_| SessionError::Closed)?;
        match tokio::time::timeout(self.eval_timeout, answer).await {
            Ok(Ok(output)) => Ok(output),
            Ok(Err(_)) => Err(SessionError::Closed),
            Err(_) => Err(SessionError::Timeout),
        }
    }
}

struct State {
    hosts: Vec<Arc<dyn HostObject>>,
    methods: Vec<Vec<&'static str>>,
    runtime: tokio::runtime::Handle,
    limits: Limits,
    logs: Vec<String>,
    log_bytes: usize,
    outputs: Vec<Output>,
    output_bytes: usize,
    host_calls: u32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn run(
    hosts: Vec<Arc<dyn HostObject>>,
    limits: Limits,
    runtime: tokio::runtime::Handle,
    jobs: &mpsc::Receiver<Job>,
) {
    let mut context = Context::default();
    context
        .runtime_limits_mut()
        .set_loop_iteration_limit(limits.loop_iterations);
    context
        .runtime_limits_mut()
        .set_recursion_limit(limits.recursion);
    let methods = hosts
        .iter()
        .map(|host| host.methods().iter().map(|m| m.name).collect())
        .collect();
    if let Err(error) = register(&mut context, &hosts) {
        tracing::error!(%error, "registering the script globals failed");
        return;
    }
    let mut scope = match context
        .eval(Source::from_bytes(&format!("({SCOPE})")))
        .map(|scope| scope.as_callable())
    {
        Ok(Some(scope)) => scope,
        Ok(None) => {
            tracing::error!("the REPL scope is no function");
            return;
        }
        Err(error) => {
            tracing::error!(%error, "creating the REPL scope failed");
            return;
        }
    };
    STATE.with_borrow_mut(|state| {
        *state = Some(State {
            hosts,
            methods,
            runtime,
            limits,
            logs: Vec::new(),
            log_bytes: 0,
            outputs: Vec::new(),
            output_bytes: 0,
            host_calls: 0,
        });
    });
    while let Ok(job) = jobs.recv() {
        let output = eval(&mut context, &mut scope, &job.code, &limits);
        // The caller may have timed out and gone.
        let _ = job.reply.send(output);
    }
}

fn register(context: &mut Context, hosts: &[Arc<dyn HostObject>]) -> JsResult<()> {
    for (host_index, host) in hosts.iter().enumerate() {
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
    let mut json_args = Vec::with_capacity(args.len());
    for arg in args {
        json_args.push(arg.to_json(context)?.unwrap_or(Value::Null));
    }
    let call = STATE.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        if state.host_calls >= state.limits.host_calls_per_eval {
            return Some(Err(()));
        }
        state.host_calls = state.host_calls.saturating_add(1);
        let host = Arc::clone(state.hosts.get(host_index)?);
        let method = *state.methods.get(host_index)?.get(method_index)?;
        Some(Ok((
            host,
            method,
            state.runtime.clone(),
            state.limits.host_call_timeout,
        )))
    });
    let (host, method, runtime, timeout) = match call {
        Some(Ok(call)) => call,
        Some(Err(())) => return Err(js_error("too many host calls")),
        None => return Err(js_error("no such method")),
    };
    let result = runtime
        .block_on(async move { tokio::time::timeout(timeout, host.call(method, json_args)).await });
    match result {
        Ok(Ok(value)) => JsValue::from_json(&value, context),
        Ok(Err(error)) => Err(js_error(error.message)),
        Err(_) => Err(js_error("the call timed out")),
    }
}

fn js_error(message: impl Into<std::borrow::Cow<'static, str>>) -> JsError {
    JsNativeError::error().with_message(message).into()
}

/// `describe(name)`: the reference of the host object `name`, or of its
/// method `object.method`. It reads what the objects say about themselves,
/// so it is no host call.
fn describe_global(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.first().and_then(JsValue::as_string) else {
        return Err(js_error(
            "describe takes the name of an object or of one of its methods",
        ));
    };
    let name = name.to_std_string_escaped();
    let reference = STATE.with_borrow(|state| {
        state
            .as_ref()
            .and_then(|state| describe(&state.hosts, &name))
    });
    match reference {
        Some(reference) => JsValue::from_json(&reference, context),
        None => Err(js_error(format!("nothing is named `{name}`"))),
    }
}

fn console_line(_: &JsValue, args: &[JsValue], _: &mut Context) -> JsResult<JsValue> {
    let line = args
        .iter()
        .map(|arg| match arg.as_string() {
            Some(text) => text.to_std_string_escaped(),
            None => arg.display().to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ");
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut() {
            let bytes = state.log_bytes.saturating_add(line.len());
            if bytes <= state.limits.max_log_bytes {
                state.log_bytes = bytes;
                state.logs.push(line);
            }
        }
    });
    Ok(JsValue::undefined())
}

/// `print(name, value)`: keeps `value` as an output of the input, and
/// returns it. A print that would take the outputs over
/// [`Limits::max_result_bytes`] throws and keeps nothing.
fn print(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let Some(name) = args.first().and_then(JsValue::as_string) else {
        return Err(js_error("print takes a name and a value"));
    };
    let name = name.to_std_string_escaped();
    let value = args.get(1).cloned().unwrap_or_default();
    let Ok(json) = value.to_json(context) else {
        return Err(js_error(format!("the value of `{name}` is not JSON")));
    };
    let json = json.unwrap_or(Value::Null);
    let size = serde_json::to_vec(&json)
        .map_or(usize::MAX, |bytes| bytes.len())
        .saturating_add(name.len());
    let kept = STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else {
            return false;
        };
        let bytes = state.output_bytes.saturating_add(size);
        if bytes > state.limits.max_result_bytes {
            return false;
        }
        state.output_bytes = bytes;
        state.outputs.push(Output { name, value: json });
        true
    });
    if !kept {
        return Err(js_error("the output limit is reached"));
    }
    Ok(value)
}

fn eval(context: &mut Context, scope: &mut JsObject, code: &str, limits: &Limits) -> EvalOutput {
    if code.len() > limits.max_code_bytes {
        return EvalOutput {
            result: Err(ScriptError::Limit("code size")),
            outputs: Vec::new(),
            logs: Vec::new(),
        };
    }
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut() {
            state.logs.clear();
            state.log_bytes = 0;
            state.outputs.clear();
            state.output_bytes = 0;
            state.host_calls = 0;
        }
    });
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
    let (outputs, output_bytes, logs) = STATE.with_borrow_mut(|state| match state.as_mut() {
        Some(state) => (
            std::mem::take(&mut state.outputs),
            state.output_bytes,
            std::mem::take(&mut state.logs),
        ),
        None => (Vec::new(), 0, Vec::new()),
    });
    let result = result.map_err(script_error).and_then(|value| {
        let value = match value.to_json(context) {
            Ok(value) => value.unwrap_or(Value::Null),
            Err(_) => return Err(ScriptError::Thrown("the result is not JSON".into())),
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
        logs,
    }
}

fn script_error(error: JsError) -> ScriptError {
    match error.as_engine() {
        Some(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration)) => {
            ScriptError::Limit("loop iterations")
        }
        Some(EngineError::RuntimeLimit(_)) => ScriptError::Limit("recursion"),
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
mod tests {
    use serde_json::json;

    use super::*;
    use crate::host::{HostError, HostFuture, MethodSpec, api_index};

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
                    params: Some(json!({"type": "object"})),
                },
                MethodSpec {
                    name: "fail",
                    description: "Fails",
                    params: None,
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

    fn session() -> ScriptSession {
        session_with(Limits::default())
    }

    fn session_with(limits: Limits) -> ScriptSession {
        let hosts: Vec<Arc<dyn HostObject>> = vec![Arc::new(Echo)];
        let Ok(session) = ScriptSession::spawn(hosts, limits, tokio::runtime::Handle::current())
        else {
            unreachable!("spawning the thread failed")
        };
        session
    }

    async fn run(session: &ScriptSession, code: &str) -> EvalOutput {
        match session.eval(code.into()).await {
            Ok(output) => output,
            Err(error) => unreachable!("{code}: {error}"),
        }
    }

    async fn value(session: &ScriptSession, code: &str) -> Value {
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
            "const g = print('g', echo.say(1)); print('g', 2); console.log('before');\n\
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
        // `print` returns the value it printed.
        assert_eq!(value(&session, "g.said").await, json!(1));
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
    async fn describe_documents_an_object_or_one_method() {
        let session = session();
        assert_eq!(
            value(&session, "describe('echo.say')").await,
            json!({
                "method": "echo.say",
                "description": "Says x",
                "args": {"type": "object"},
            })
        );
        assert_eq!(
            value(&session, "describe('echo')").await,
            json!({
                "object": "echo",
                "description": "Echoes",
                "methods": [
                    {"method": "echo.say", "description": "Says x", "args": {"type": "object"}},
                    {"method": "echo.fail", "description": "Fails", "args": null},
                ],
            })
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn describe_throws_for_a_name_nothing_has() {
        let session = session();
        assert_eq!(
            value(
                &session,
                "['echo.nope', 'nope', undefined].map(name => { \
                     try { describe(name) } catch (e) { return e.message } \
                 })"
            )
            .await,
            json!([
                "nothing is named `echo.nope`",
                "nothing is named `nope`",
                "describe takes the name of an object or of one of its methods",
            ])
        );
    }

    #[test]
    fn the_index_names_each_objects_calls_without_their_schemas() {
        let hosts: Vec<Arc<dyn HostObject>> = vec![Arc::new(Echo)];
        assert_eq!(
            api_index(&hosts),
            "- echo: Echoes Methods: say(args), fail()\n"
        );
    }
}
