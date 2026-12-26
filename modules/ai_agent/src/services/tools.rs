//! The rig tool an agent may be given, `run_script`, and the script
//! globals it runs against: the modules' AI toolsets.

use ai_toolset::{Approver, ToolError, Toolset, Toolsets};
use automation_script::{
    EvalOutput, Globals, HostError, HostFuture, HostObject, Limits, MethodSpec, ScriptSession,
    SessionError,
};
use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use rebac::Caller;
use rig::completion::message::{DocumentSourceKind, Image, ImageMediaType, ToolResultContent};
use rig::tool::{Tool, ToolContext, ToolExecutionError, ToolOutput};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Mutex;

/// The most characters of a script's answer the model reads. The answer
/// stays in the conversation's history, so one past what the model's
/// context holds would fail every later call of the conversation.
const MAX_ANSWER_CHARS: usize = 32_000;

/// `answer`, a script's answer as JSON text, cut to its first
/// [`MAX_ANSWER_CHARS`] characters and a note on reading less; `None` when
/// it fits.
fn cut_answer(answer: &str) -> Option<String> {
    let (end, _) = answer.char_indices().nth(MAX_ANSWER_CHARS)?;
    let total = answer.chars().count();
    Some(format!(
        "{}\n[Cut: the answer is {total} characters long and only its first \
         {MAX_ANSWER_CHARS} are shown. Print only the part you need, such as one field, a \
         filtered list or a slice of a text.]",
        &answer[..end]
    ))
}

/// A toolset as a script global of one caller: the operations the caller
/// may use, each run as that caller once `approver` admits it.
struct Global {
    toolset: Arc<dyn Toolset>,
    caller: Caller,
    methods: Vec<MethodSpec>,
    approver: Arc<dyn Approver>,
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
                .call(&self.caller, method, argument, &*self.approver)
                .await
                .map_err(|error| HostError::new(error.to_string()))
        })
    }
}

/// The globals `caller`'s scripts reach: each toolset named in `allow`,
/// with the operations its permission gate lets the caller use now, each
/// call put to `approver` once its rule is proven. A toolset the caller may
/// use nothing of is no global, so the agent is told nothing about it.
pub async fn globals(
    toolsets: &Toolsets,
    caller: &Caller,
    allow: &[String],
    approver: Arc<dyn Approver>,
) -> Result<Vec<Arc<dyn HostObject>>, ToolError> {
    let mut globals: Vec<Arc<dyn HostObject>> = Vec::new();
    for toolset in toolsets.iter() {
        if !allow.iter().any(|name| name == toolset.namespace()) {
            continue;
        }
        let permitted = toolset.permitted(caller).await?;
        let methods: Vec<MethodSpec> = toolset
            .ops()
            .iter()
            .filter(|op| permitted.contains(&op.name))
            .map(|op| MethodSpec {
                name: op.name,
                description: op.description,
                input: op.input.clone(),
                output: op.output.clone(),
            })
            .collect();
        if methods.is_empty() {
            continue;
        }
        globals.push(Arc::new(Global {
            toolset: toolset.clone(),
            caller: caller.clone(),
            methods,
            approver: approver.clone(),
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
    type Output = ToolOutput;
    type Error = ToolExecutionError;

    fn description(&self) -> String {
        "Run JavaScript against the objects and classes the system prompt lists, as the next \
         input of a REPL: what earlier calls in this run declared stays reachable, and \
         declaring a name again replaces it. The input is the body of an async function. Every \
         call that reaches the system returns a Promise: a method of an object, a method of a \
         FileVFD or DirectoryVFD, and `show`. `await` each one, or `await Promise.all([...])` to \
         run several at once. `print(name, value)` adds a value to the result and returns \
         nothing; only the value of the last expression is echoed, so print every other value \
         you need to read. The answer is cut past 32 000 characters, so print only the parts of \
         a large value you need. `describe(name, depth = 1)` returns the TypeScript declarations \
         of an object or class, or of one of its methods, with `depth` levels of the types they \
         name."
            .to_owned()
    }

    fn parameters(&self) -> Value {
        schemars::schema_for!(RunScriptArgs).to_value()
    }

    async fn call(
        &self,
        _: &mut ToolContext,
        args: RunScriptArgs,
    ) -> Result<ToolOutput, ToolExecutionError> {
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
        answer(output)
    }
}

/// What the model reads of `output`: its JSON, then the pictures it showed.
/// A script that failed answers an error, which carries no picture.
fn answer(output: EvalOutput) -> Result<ToolOutput, ToolExecutionError> {
    let outputs: Vec<Value> = output
        .outputs
        .into_iter()
        .map(|output| json!({ "name": output.name, "value": output.value }))
        .collect();
    let result = match output.result {
        Ok(result) => result,
        // What the script printed and logged before it failed is kept.
        Err(error) => {
            let answer =
                json!({ "error": error.to_string(), "outputs": outputs, "logs": output.logs })
                    .to_string();
            return Err(ToolExecutionError::other(
                cut_answer(&answer).unwrap_or(answer),
            ));
        }
    };
    let mut answer = json!({ "result": result, "outputs": outputs, "logs": output.logs });
    if !output.pictures.is_empty() {
        answer["pictures"] = output
            .pictures
            .iter()
            .map(|picture| json!({ "name": picture.name, "path": picture.path }))
            .collect();
    }
    let answer = match cut_answer(&answer.to_string()) {
        Some(cut) => ToolResultContent::text(cut),
        None => ToolResultContent::json(answer),
    };
    let pictures = output.pictures.into_iter().map(|picture| {
        ToolResultContent::Image(Image {
            media_type: ImageMediaType::sniff(&picture.body),
            data: DocumentSourceKind::base64(BASE64_STANDARD.encode(&picture.body)),
            ..Image::default()
        })
    });
    ToolOutput::content(std::iter::once(answer).chain(pictures).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai_toolset::{
        Effect, OnOrganization, OpCall, Operation, Operations, Proof, ToolFuture, Toolbox, toolset,
    };
    use automation_script::{Picture, ScriptError};
    use rebac::{Action, AuthMethod, Organization, Subject};
    use std::marker::PhantomData;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;
    use uuid::Uuid;
    use wakuwaku::proof::{CheckOrder, DeniedReason, Predicate, ValidateContext, ValidateError};

    static NOT_GRANTED: DeniedReason = DeniedReason("not granted");

    /// What the caller may use.
    struct Grants {
        list: bool,
        remove: bool,
    }

    impl ValidateContext for Grants {
        type IoError = ToolError;
    }

    struct MayList;

    impl Predicate<Action<Organization>> for MayList {
        type Ctx = Grants;

        async fn check(
            _: &Action<Organization>,
            grants: &Grants,
            _: CheckOrder,
        ) -> Result<Self, ValidateError<ToolError>> {
            grants
                .list
                .then_some(Self)
                .ok_or(ValidateError::Deny(NOT_GRANTED))
        }
    }

    struct MayRemove;

    impl Predicate<Action<Organization>> for MayRemove {
        type Ctx = Grants;

        async fn check(
            _: &Action<Organization>,
            grants: &Grants,
            _: CheckOrder,
        ) -> Result<Self, ValidateError<ToolError>> {
            grants
                .remove
                .then_some(Self)
                .ok_or(ValidateError::Deny(NOT_GRANTED))
        }
    }

    trait Name: 'static {
        const NAME: &'static str;
    }

    struct Open;
    impl Name for Open {
        const NAME: &'static str = "open";
    }

    struct Closed;
    impl Name for Closed {
        const NAME: &'static str = "closed";
    }

    struct Other;
    impl Name for Other {
        const NAME: &'static str = "other";
    }

    /// A toolset `N` of `list` and `remove`, counting the calls it runs.
    struct Things<N> {
        grants: Grants,
        calls: Arc<AtomicUsize>,
        name: PhantomData<fn() -> N>,
    }

    impl<N: Name> Toolbox for Things<N> {
        const NAMESPACE: &'static str = N::NAME;
        const DESCRIPTION: &'static str = "A test toolset.";
        type Ctx = Grants;

        fn ctx(&self) -> &Grants {
            &self.grants
        }

        fn operations() -> Operations<Self> {
            Operations::new().with::<List>().with::<Remove>()
        }
    }

    /// Answers its name and argument.
    struct List;

    impl<N: Name> Operation<Things<N>> for List {
        const NAME: &'static str = "list";
        const DESCRIPTION: &'static str = "List.";
        const EFFECT: Effect = Effect::Read;
        type Args = Value;
        type Output = Value;
        type Scope = OnOrganization;
        type Rule = MayList;

        async fn run(
            things: &Things<N>,
            _: Proof<Things<N>, Self>,
            args: Value,
        ) -> Result<Value, ToolError> {
            things.calls.fetch_add(1, Ordering::SeqCst);
            Ok(json!({ "op": "list", "args": args }))
        }
    }

    struct Remove;

    impl<N: Name> Operation<Things<N>> for Remove {
        const NAME: &'static str = "remove";
        const DESCRIPTION: &'static str = "Remove.";
        const EFFECT: Effect = Effect::Destroy;
        type Args = Value;
        type Output = Value;
        type Scope = OnOrganization;
        type Rule = MayRemove;

        async fn run(
            things: &Things<N>,
            _: Proof<Things<N>, Self>,
            _: Value,
        ) -> Result<Value, ToolError> {
            things.calls.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        }
    }

    fn things<N: Name>(list: bool, remove: bool, calls: Arc<AtomicUsize>) -> Arc<dyn Toolset> {
        toolset(Things::<N> {
            grants: Grants { list, remove },
            calls,
            name: PhantomData,
        })
    }

    /// Admits every call.
    struct AdmitAll;

    impl Approver for AdmitAll {
        fn approve<'a>(&'a self, _: OpCall<'a>) -> ToolFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    /// Refuses every call of a `Destroy` operation with "no".
    struct NoDestroy;

    impl Approver for NoDestroy {
        fn approve<'a>(&'a self, call: OpCall<'a>) -> ToolFuture<'a, ()> {
            Box::pin(async move {
                match call.effect {
                    Effect::Destroy => Err(ToolError::new("no")),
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
            things::<Open>(true, false, Arc::default()),
            things::<Closed>(false, false, Arc::default()),
        ]);
        let globals = globals(
            &toolsets,
            &caller(),
            &allow(&["open", "closed"]),
            Arc::new(AdmitAll),
        )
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
            things::<Open>(true, false, Arc::default()),
            things::<Other>(true, false, Arc::default()),
        ]);
        let globals = globals(&toolsets, &caller(), &allow(&["other"]), Arc::new(AdmitAll))
            .await
            .unwrap();
        let names: Vec<&str> = globals.iter().map(|global| global.name()).collect();
        assert_eq!(names, ["other"]);
    }

    #[tokio::test]
    async fn a_method_passes_its_first_argument_to_the_operation() {
        let toolsets = Toolsets::new(vec![things::<Open>(true, false, Arc::default())]);
        let globals = globals(&toolsets, &caller(), &allow(&["open"]), Arc::new(AdmitAll))
            .await
            .unwrap();
        let result = globals[0]
            .call("list", vec![json!({ "page": 2 }), json!("ignored")])
            .await
            .unwrap();
        assert_eq!(result, json!({ "op": "list", "args": { "page": 2 } }));
    }

    #[tokio::test]
    async fn a_refusing_approver_keeps_the_operation_from_running() {
        let calls = Arc::new(AtomicUsize::new(0));
        let toolsets = Toolsets::new(vec![things::<Open>(true, true, calls.clone())]);
        let globals = globals(&toolsets, &caller(), &allow(&["open"]), Arc::new(NoDestroy))
            .await
            .unwrap();
        let refused = globals[0].call("remove", vec![json!({ "id": 1 })]).await;
        assert_eq!(refused.unwrap_err().to_string(), "no");
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        globals[0].call("list", vec![]).await.unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn an_answer_that_fits_is_left_whole() {
        assert_eq!(cut_answer(&"é".repeat(MAX_ANSWER_CHARS)), None);
    }

    #[test]
    fn a_long_answer_keeps_its_first_characters_and_says_it_was_cut() {
        let answer = "é".repeat(MAX_ANSWER_CHARS + 1);
        let cut = cut_answer(&answer).unwrap();
        let (kept, note) = cut.split_once('\n').unwrap();
        assert_eq!(kept, "é".repeat(MAX_ANSWER_CHARS));
        assert!(note.contains(&format!("{} characters", MAX_ANSWER_CHARS + 1)));
    }

    fn shown(name: &str, body: &'static [u8]) -> Picture {
        Picture {
            name: name.into(),
            path: format!("/session/{name}.jpg"),
            body: body.into(),
        }
    }

    #[test]
    fn shown_pictures_follow_the_answer_that_lists_them() {
        let output = answer(EvalOutput {
            result: Ok(Value::Null),
            outputs: Vec::new(),
            pictures: vec![
                shown("a", b"\xff\xd8\xffa"),
                shown("b", b"\x89PNG\r\n\x1a\n"),
            ],
            logs: Vec::new(),
        })
        .unwrap();
        let [ToolResultContent::Json { value }, first, second] = output.as_content() else {
            unreachable!("the answer and two pictures: {output:?}")
        };
        assert_eq!(
            value["pictures"],
            json!([
                { "name": "a", "path": "/session/a.jpg" },
                { "name": "b", "path": "/session/b.jpg" },
            ])
        );
        let image = |media_type, data: &str| {
            ToolResultContent::Image(Image {
                data: DocumentSourceKind::base64(data),
                media_type: Some(media_type),
                ..Image::default()
            })
        };
        assert_eq!(first, &image(ImageMediaType::JPEG, "/9j/YQ=="));
        assert_eq!(second, &image(ImageMediaType::PNG, "iVBORw0KGgo="));
    }

    #[test]
    fn a_failed_script_shows_no_picture() {
        let failed = answer(EvalOutput {
            result: Err(ScriptError::Thrown("boom".into())),
            outputs: Vec::new(),
            pictures: vec![shown("a", b"\xff\xd8\xff")],
            logs: Vec::new(),
        });
        assert!(failed.unwrap_err().to_string().contains("boom"));
    }
}
