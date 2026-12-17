//! A script session: one thread owning one boa `Context`.

use std::{cell::RefCell, sync::Arc, sync::mpsc, time::Duration};

use boa_engine::{
    Context, JsError, JsNativeError, JsResult, JsString, JsValue, NativeFunction, Source,
    error::{EngineError, RuntimeLimitError},
    object::ObjectInitializer,
    property::Attribute,
};
use serde_json::Value;
use tokio::sync::oneshot;

use crate::host::{HostObject, describe};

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
    /// Size of the JSON result of one `eval`.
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

/// The outcome of one `eval`.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalOutput {
    /// The value of the last expression; `null` for `undefined`.
    pub value: Value,
    /// The console lines the script wrote.
    pub logs: Vec<String>,
}

/// Why an `eval` failed.
#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    /// An uncaught exception or a syntax error.
    #[error("{0}")]
    Thrown(String),
    /// A limit was hit: "loop iterations", "recursion", "host calls", "code size" or "result size".
    #[error("limit exceeded: {0}")]
    Limit(&'static str),
    /// The script ran past its time.
    #[error("the script timed out")]
    Timeout,
    /// The session's thread is gone.
    #[error("the script session ended")]
    Closed,
}

struct Job {
    code: String,
    reply: oneshot::Sender<Result<EvalOutput, ScriptError>>,
}

/// A JavaScript session whose globals persist between [`ScriptSession::eval`]s.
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

    /// Runs `code` and returns the value of its last expression.
    pub async fn eval(&self, code: String) -> Result<EvalOutput, ScriptError> {
        let (reply, answer) = oneshot::channel();
        self.jobs
            .send(Job { code, reply })
            .map_err(|_| ScriptError::Closed)?;
        match tokio::time::timeout(self.eval_timeout, answer).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(ScriptError::Closed),
            Err(_) => Err(ScriptError::Timeout),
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
    STATE.with_borrow_mut(|state| {
        *state = Some(State {
            hosts,
            methods,
            runtime,
            limits,
            logs: Vec::new(),
            log_bytes: 0,
            host_calls: 0,
        });
    });
    while let Ok(job) = jobs.recv() {
        let result = eval(&mut context, &job.code, &limits);
        // The caller may have timed out and gone.
        let _ = job.reply.send(result);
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

fn eval(context: &mut Context, code: &str, limits: &Limits) -> Result<EvalOutput, ScriptError> {
    if code.len() > limits.max_code_bytes {
        return Err(ScriptError::Limit("code size"));
    }
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state.as_mut() {
            state.logs.clear();
            state.log_bytes = 0;
            state.host_calls = 0;
        }
    });
    let result = context.eval(Source::from_bytes(code));
    // Run promise jobs a script may have queued.
    let _ = context.run_jobs();
    let logs = STATE.with_borrow_mut(|state| {
        state
            .as_mut()
            .map(|state| std::mem::take(&mut state.logs))
            .unwrap_or_default()
    });
    let value = result.map_err(script_error)?;
    let value = match value.to_json(context) {
        Ok(value) => value.unwrap_or(Value::Null),
        Err(_) => return Err(ScriptError::Thrown("the result is not JSON".into())),
    };
    let size = serde_json::to_vec(&value).map_or(usize::MAX, |bytes| bytes.len());
    if size > limits.max_result_bytes {
        return Err(ScriptError::Limit("result size"));
    }
    Ok(EvalOutput { value, logs })
}

fn script_error(error: JsError) -> ScriptError {
    match error.as_engine() {
        Some(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration)) => {
            ScriptError::Limit("loop iterations")
        }
        Some(EngineError::RuntimeLimit(_)) => ScriptError::Limit("recursion"),
        _ => ScriptError::Thrown(error.to_string()),
    }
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
        let hosts: Vec<Arc<dyn HostObject>> = vec![Arc::new(Echo)];
        let Ok(session) =
            ScriptSession::spawn(hosts, Limits::default(), tokio::runtime::Handle::current())
        else {
            unreachable!("spawning the thread failed")
        };
        session
    }

    async fn value(session: &ScriptSession, code: &str) -> Value {
        match session.eval(code.into()).await {
            Ok(output) => output.value,
            Err(error) => unreachable!("{code}: {error}"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn globals_persist_between_evals() {
        let session = session();
        value(&session, "var n = 1").await;
        assert_eq!(value(&session, "n + 1").await, json!(2));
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
        let result = session.eval("while(true){}".into()).await;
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
        let Ok(output) = session
            .eval("console.log('a', 1); console.error('b'); 3".into())
            .await
        else {
            unreachable!("the eval failed")
        };
        assert_eq!(output.logs, vec!["a 1".to_owned(), "b".to_owned()]);
        assert_eq!(output.value, json!(3));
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
