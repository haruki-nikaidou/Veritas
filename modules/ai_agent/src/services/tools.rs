//! The rig tools an agent may be given: `run_script` and `load_skill`.

use crate::services::skill::{LoadSkill, SkillService};
use automation_script::{HostObject, Limits, ScriptError, ScriptSession};
use kanau::processor::Processor;
use rig::tool::{Tool, ToolContext, ToolExecutionError};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Mutex;

/// The JavaScript objects a caller's scripts reach, each acting with the
/// caller's own permissions.
pub trait HostFactory: Send + Sync + 'static {
    fn hosts(&self, caller: &rebac::Caller) -> Vec<Arc<dyn HostObject>>;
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
        "Run JavaScript against Veritas' internal APIs. Globals persist between calls in this \
         run. No file, network or shell access. The value of the last expression is returned."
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
