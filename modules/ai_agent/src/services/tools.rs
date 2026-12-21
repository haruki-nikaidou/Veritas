//! The rig tool an agent may be given, `run_script`, and the script
//! globals it runs against: the modules' AI toolsets.

use ai_toolset::{Effect, ToolError, Toolset, Toolsets};
use automation_script::{
    Globals, HostError, HostFuture, HostObject, Limits, MethodSpec, ScriptSession, SessionError,
};
use rebac::Caller;
use rig::tool::{Tool, ToolContext, ToolExecutionError};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::Mutex;

/// One call of a toolset operation, as a gate sees it.
#[derive(Debug, Clone, Copy)]
pub struct OpCall<'a> {
    pub toolset: &'static str,
    pub op: &'static str,
    pub effect: Effect,
    pub args: &'a Value,
}

/// Asked before each toolset operation of a run. `Err(message)` refuses
/// the call: the script sees `message` thrown.
pub trait OpGate: Send + Sync + 'static {
    fn admit<'a>(
        &'a self,
        call: OpCall<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;
}

/// A toolset as a script global of one caller: the operations the caller
/// may use, each run as that caller once the gate admits it.
struct Global {
    toolset: Arc<dyn Toolset>,
    caller: Caller,
    methods: Vec<MethodSpec>,
    /// The effect of each method.
    effects: Vec<(&'static str, Effect)>,
    gate: Option<Arc<dyn OpGate>>,
}

impl HostObject for Global {
    fn name(&self) -> &'static str {
        self.toolset.namespace()
    }

    fn description(&self) -> &'static str {
        self.toolset.description()
    }

    fn methods(&self) -> Vec<MethodSpec> {
        self.methods.clone()
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            let argument = args.into_iter().next().unwrap_or(Value::Null);
            if let Some(gate) = &self.gate {
                let Some(&(op, effect)) = self.effects.iter().find(|(name, _)| *name == method)
                else {
                    return Err(HostError::new(format!("no such method: {method}")));
                };
                gate.admit(OpCall {
                    toolset: self.toolset.namespace(),
                    op,
                    effect,
                    args: &argument,
                })
                .await
                .map_err(HostError::new)?;
            }
            self.toolset
                .call(&self.caller, method, argument)
                .await
                .map_err(|error| HostError::new(error.to_string()))
        })
    }
}

/// The globals `caller`'s scripts reach: each toolset named in `allow`,
/// with the operations its permission gate lets the caller use now, each
/// call asked of `gate` first. A toolset the caller may use nothing of is
/// no global, so the agent is told nothing about it.
pub async fn globals(
    toolsets: &Toolsets,
    caller: &Caller,
    allow: &[String],
    gate: Option<Arc<dyn OpGate>>,
) -> Result<Vec<Arc<dyn HostObject>>, ToolError> {
    let mut globals: Vec<Arc<dyn HostObject>> = Vec::new();
    for toolset in toolsets.iter() {
        if !allow.iter().any(|name| name == toolset.namespace()) {
            continue;
        }
        let permitted = toolset.permitted(caller).await?;
        let ops: Vec<_> = toolset
            .ops()
            .iter()
            .filter(|op| permitted.contains(&op.name))
            .collect();
        if ops.is_empty() {
            continue;
        }
        globals.push(Arc::new(Global {
            toolset: toolset.clone(),
            caller: caller.clone(),
            methods: ops
                .iter()
                .map(|op| MethodSpec {
                    name: op.name,
                    description: op.description,
                    params: op.input.as_deref().cloned().map(Value::Object),
                })
                .collect(),
            effects: ops.iter().map(|op| (op.name, op.effect)).collect(),
            gate: gate.clone(),
        }));
    }
    Ok(globals)
}

/// The arguments of `run_script`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunScriptArgs {
    /// JavaScript to evaluate.
    pub code: String,
}

/// Runs the agent's JavaScript against [`Globals`]. One script session
/// lives as long as the tool, so each call is the next input of one REPL.
pub struct RunScript {
    globals: Globals,
    session: Arc<Mutex<Option<ScriptSession>>>,
}

impl RunScript {
    pub fn new(globals: Globals) -> Self {
        Self {
            globals,
            session: Arc::new(Mutex::new(None)),
        }
    }
}

impl Tool for RunScript {
    const NAME: &'static str = "run_script";
    type Args = RunScriptArgs;
    type Output = Value;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "Run JavaScript against the objects and classes the system prompt lists, as the next \
         input of a REPL: what earlier calls in this run declared stays reachable, and \
         declaring a name again replaces it. `print(name, value)` adds a value to the result \
         and returns it; only the value of the last expression is echoed, so print every other \
         value you need to read. `describe(name)` returns the reference of an object or class, \
         or of one of its methods."
            .to_owned()
    }

    fn parameters(&self) -> Value {
        schemars::schema_for!(RunScriptArgs).to_value()
    }

    async fn call(
        &self,
        _: &mut ToolContext,
        args: RunScriptArgs,
    ) -> Result<Value, ToolExecutionError> {
        let mut slot = self.session.lock().await;
        let session = match slot.take() {
            Some(session) => session,
            None => ScriptSession::spawn(
                self.globals.clone(),
                Limits::default(),
                tokio::runtime::Handle::current(),
            )
            .map_err(|error| ToolExecutionError::other(format!("no script session: {error}")))?,
        };
        let output = match session.eval(args.code).await {
            Ok(output) => output,
            // The session may still be busy, or is gone: the next call
            // starts a new one.
            Err(SessionError::Timeout | SessionError::Closed) => {
                return Err(ToolExecutionError::other(
                    "the script timed out; its state was reset",
                ));
            }
        };
        *slot = Some(session);
        let outputs: Vec<Value> = output
            .outputs
            .into_iter()
            .map(|output| json!({ "name": output.name, "value": output.value }))
            .collect();
        match output.result {
            Ok(result) => Ok(json!({ "result": result, "outputs": outputs, "logs": output.logs })),
            // What the script printed and logged before it failed is kept.
            Err(error) => Err(ToolExecutionError::other(
                json!({ "error": error.to_string(), "outputs": outputs, "logs": output.logs })
                    .to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_toolset::{Effect, OpSpec, ToolFuture};
    use rebac::{AuthMethod, Subject};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;
    use uuid::Uuid;

    /// A toolset of `list` and `remove` whose gate lets `permitted` through,
    /// counting the calls it runs.
    struct Gated {
        namespace: &'static str,
        ops: Vec<OpSpec>,
        permitted: Vec<&'static str>,
        calls: Arc<AtomicUsize>,
    }

    impl Gated {
        fn toolset(namespace: &'static str, permitted: Vec<&'static str>) -> Arc<dyn Toolset> {
            Self::counted(namespace, permitted, Arc::default())
        }

        fn counted(
            namespace: &'static str,
            permitted: Vec<&'static str>,
            calls: Arc<AtomicUsize>,
        ) -> Arc<dyn Toolset> {
            Arc::new(Self {
                namespace,
                ops: vec![
                    OpSpec::new("list", "List.", Effect::Read),
                    OpSpec::new("remove", "Remove.", Effect::Destroy),
                ],
                permitted,
                calls,
            })
        }
    }

    impl Toolset for Gated {
        fn namespace(&self) -> &'static str {
            self.namespace
        }

        fn description(&self) -> &'static str {
            "A test toolset."
        }

        fn ops(&self) -> &[OpSpec] {
            &self.ops
        }

        fn permitted<'a>(&'a self, _: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
            Box::pin(async { Ok(self.permitted.clone()) })
        }

        fn call<'a>(&'a self, _: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Ok(json!({ "op": op, "args": args }))
            })
        }
    }

    /// Refuses every call of a `Destroy` operation with "no".
    struct NoDestroy;

    impl OpGate for NoDestroy {
        fn admit<'a>(
            &'a self,
            call: OpCall<'a>,
        ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>> {
            Box::pin(async move {
                match call.effect {
                    Effect::Destroy => Err("no".to_owned()),
                    _ => Ok(()),
                }
            })
        }
    }

    #[allow(clippy::disallowed_methods)]
    fn caller() -> Caller {
        Caller::new(
            Subject::Member(Uuid::from_u128(1)),
            Uuid::from_u128(2),
            SystemTime::UNIX_EPOCH,
            vec![AuthMethod::Passkey],
        )
    }

    fn allow(namespaces: &[&str]) -> Vec<String> {
        namespaces.iter().map(|name| (*name).to_owned()).collect()
    }

    #[tokio::test]
    async fn a_script_reaches_only_what_the_gate_lets_through() {
        let toolsets = Toolsets::new(vec![
            Gated::toolset("open", vec!["list"]),
            Gated::toolset("closed", Vec::new()),
        ]);
        let globals = globals(&toolsets, &caller(), &allow(&["open", "closed"]), None)
            .await
            .unwrap();
        let reached: Vec<(&str, Vec<&str>)> = globals
            .iter()
            .map(|global| {
                let methods = global.methods().iter().map(|method| method.name).collect();
                (global.name(), methods)
            })
            .collect();
        assert_eq!(reached, [("open", vec!["list"])]);
    }

    #[tokio::test]
    async fn a_toolset_left_out_of_allow_is_no_global() {
        let toolsets = Toolsets::new(vec![
            Gated::toolset("open", vec!["list"]),
            Gated::toolset("other", vec!["list"]),
        ]);
        let globals = globals(&toolsets, &caller(), &allow(&["other"]), None)
            .await
            .unwrap();
        let names: Vec<&str> = globals.iter().map(|global| global.name()).collect();
        assert_eq!(names, ["other"]);
    }

    #[tokio::test]
    async fn a_method_passes_its_first_argument_to_the_operation() {
        let toolsets = Toolsets::new(vec![Gated::toolset("open", vec!["list"])]);
        let globals = globals(&toolsets, &caller(), &allow(&["open"]), None)
            .await
            .unwrap();
        let result = globals[0]
            .call("list", vec![json!({ "page": 2 }), json!("ignored")])
            .await
            .unwrap();
        assert_eq!(result, json!({ "op": "list", "args": { "page": 2 } }));
    }

    #[tokio::test]
    async fn a_refusing_gate_keeps_the_operation_from_running() {
        let calls = Arc::new(AtomicUsize::new(0));
        let toolsets = Toolsets::new(vec![Gated::counted(
            "open",
            vec!["list", "remove"],
            calls.clone(),
        )]);
        let globals = globals(
            &toolsets,
            &caller(),
            &allow(&["open"]),
            Some(Arc::new(NoDestroy)),
        )
        .await
        .unwrap();
        let refused = globals[0].call("remove", vec![json!({ "id": 1 })]).await;
        assert_eq!(refused.unwrap_err().to_string(), "no");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        globals[0].call("list", vec![]).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
