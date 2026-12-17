//! The rig tools an agent may be given, `run_script` and `load_skill`, and
//! the script globals `run_script` runs against: the modules' AI toolsets.

use crate::services::skill::{LoadSkill, SkillService};
use ai_toolset::{ToolError, Toolset, Toolsets};
use automation_script::{
    HostError, HostFuture, HostObject, Limits, MethodSpec, ScriptError, ScriptSession,
};
use kanau::processor::Processor;
use rebac::Caller;
use rig::tool::{Tool, ToolContext, ToolExecutionError};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Mutex;

/// A toolset as a script global of one caller: the operations the caller
/// may use, each run as that caller.
struct Global {
    toolset: Arc<dyn Toolset>,
    caller: Caller,
    methods: Vec<MethodSpec>,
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
            self.toolset
                .call(&self.caller, method, argument)
                .await
                .map_err(|error| HostError::new(error.to_string()))
        })
    }
}

/// The globals `caller`'s scripts reach: each toolset with the operations
/// its permission gate lets the caller use now. A toolset the caller may
/// use nothing of is no global, so the agent is told nothing about it.
pub async fn globals(
    toolsets: &Toolsets,
    caller: &Caller,
) -> Result<Vec<Arc<dyn HostObject>>, ToolError> {
    let mut globals: Vec<Arc<dyn HostObject>> = Vec::new();
    for toolset in toolsets.iter() {
        let permitted = toolset.permitted(caller).await?;
        let methods: Vec<MethodSpec> = toolset
            .ops()
            .iter()
            .filter(|op| permitted.contains(&op.name))
            .map(|op| MethodSpec {
                name: op.name,
                description: op.description,
                params: op.input.as_deref().cloned().map(Value::Object),
            })
            .collect();
        if !methods.is_empty() {
            globals.push(Arc::new(Global {
                toolset: toolset.clone(),
                caller: caller.clone(),
                methods,
            }));
        }
    }
    Ok(globals)
}

/// The arguments of `run_script`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunScriptArgs {
    /// JavaScript to evaluate.
    pub code: String,
}

/// Runs the agent's JavaScript against [`HostObject`]s. One script session
/// lives as long as the tool, so globals persist between the calls of a
/// run.
pub struct RunScript {
    hosts: Vec<Arc<dyn HostObject>>,
    session: Arc<Mutex<Option<ScriptSession>>>,
}

impl RunScript {
    pub fn new(hosts: Vec<Arc<dyn HostObject>>) -> Self {
        Self {
            hosts,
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
        "Run JavaScript against Veritas' internal APIs. `describe(name)` returns the reference \
         of an object or of one of its methods. Globals persist between calls in this run. No \
         file, network or shell access. The value of the last expression is returned."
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
                self.hosts.clone(),
                Limits::default(),
                tokio::runtime::Handle::current(),
            )
            .map_err(|error| ToolExecutionError::other(format!("no script session: {error}")))?,
        };
        match session.eval(args.code).await {
            Ok(output) => {
                *slot = Some(session);
                Ok(json!({ "result": output.value, "logs": output.logs }))
            }
            // The session may still be busy, or is gone: the next call
            // starts a new one.
            Err(ScriptError::Timeout | ScriptError::Closed) => Err(ToolExecutionError::other(
                "the script timed out; its state was reset",
            )),
            Err(error) => {
                *slot = Some(session);
                Err(ToolExecutionError::other(error.to_string()))
            }
        }
    }
}

/// The arguments of `load_skill`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct LoadSkillArgs {
    /// The skill's name, as the system prompt lists it.
    pub name: String,
}

/// Loads a skill's instructions by name.
pub struct LoadSkillTool {
    skills: SkillService,
}

impl LoadSkillTool {
    pub const fn new(skills: SkillService) -> Self {
        Self { skills }
    }
}

impl Tool for LoadSkillTool {
    const NAME: &'static str = "load_skill";
    type Args = LoadSkillArgs;
    type Output = String;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "Load the instructions of a skill the system prompt lists, by its name.".to_owned()
    }

    fn parameters(&self) -> Value {
        schemars::schema_for!(LoadSkillArgs).to_value()
    }

    async fn call(
        &self,
        _: &mut ToolContext,
        args: LoadSkillArgs,
    ) -> Result<String, ToolExecutionError> {
        self.skills
            .process(LoadSkill { name: args.name })
            .await
            .map_err(|error| {
                tracing::warn!(%error, "loading a skill failed");
                ToolExecutionError::other("loading the skill failed")
            })?
            .ok_or_else(|| ToolExecutionError::not_found("no such skill"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_toolset::{Effect, OpSpec, ToolFuture};
    use rebac::{AuthMethod, Subject};
    use std::time::SystemTime;
    use uuid::Uuid;

    /// A toolset of `list` and `remove` whose gate lets `permitted` through.
    struct Gated {
        namespace: &'static str,
        ops: Vec<OpSpec>,
        permitted: Vec<&'static str>,
    }

    impl Gated {
        fn toolset(namespace: &'static str, permitted: Vec<&'static str>) -> Arc<dyn Toolset> {
            Arc::new(Self {
                namespace,
                ops: vec![
                    OpSpec::new("list", "List.", Effect::Read),
                    OpSpec::new("remove", "Remove.", Effect::Destroy),
                ],
                permitted,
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
            Box::pin(async move { Ok(json!({ "op": op, "args": args })) })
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

    #[tokio::test]
    async fn a_script_reaches_only_what_the_gate_lets_through() {
        let toolsets = Toolsets::new(vec![
            Gated::toolset("open", vec!["list"]),
            Gated::toolset("closed", Vec::new()),
        ]);
        let globals = globals(&toolsets, &caller()).await.unwrap();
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
    async fn a_method_passes_its_first_argument_to_the_operation() {
        let toolsets = Toolsets::new(vec![Gated::toolset("open", vec!["list"])]);
        let globals = globals(&toolsets, &caller()).await.unwrap();
        let result = globals[0]
            .call("list", vec![json!({ "page": 2 }), json!("ignored")])
            .await
            .unwrap();
        assert_eq!(result, json!({ "op": "list", "args": { "page": 2 } }));
    }
}
