//! What a module writes: its operations, each with the rule it is guarded
//! by, and the one dispatcher that proves the rule before running it.

use crate::approval::{Approver, OpCall};
use crate::spec::{Effect, OpSpec};
use crate::toolset::{ToolError, ToolFuture, Toolset, decode, encode, sealed};
use rebac::{Action, Caller, Object, Organization, STALE_AUTHENTICATION};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::any::TypeId;
use std::marker::PhantomData;
use std::sync::Arc;
use wakuwaku::proof::{CheckOrder, Predicate, Proven, ValidateContext, ValidateError, prove};

/// A module's toolset as the module writes it: the state its operations
/// run on, and the context their rules are proven in.
/// [`toolset`] turns it into the [`Toolset`] the transports run.
pub trait Toolbox: Send + Sync + Sized + 'static {
    /// The group's name: one lowercase word, unique among the toolsets
    /// (`torrents`). A script's global, and the prefix of the MCP tools.
    const NAMESPACE: &'static str;

    /// What the group is about, for the model.
    const DESCRIPTION: &'static str;

    /// What the operations' rules are proven in: the permission resolver.
    type Ctx: ValidateContext<IoError: Into<ToolError>> + Send + Sync + 'static;

    fn ctx(&self) -> &Self::Ctx;

    /// Every operation, in the order a model is shown them.
    fn operations() -> Operations<Self>;
}

/// The object an operation's rule is about.
pub type ObjectOf<T, O> = <<O as Operation<T>>::Scope as Scope<<T as Toolbox>::Ctx>>::Object;

/// What an operation runs with: the proof that its rule held for the
/// caller on the object.
pub type Proof<T, O> = Proven<Action<ObjectOf<T, O>>, <O as Operation<T>>::Rule>;

/// One operation of the toolbox `T`, an adapter like a gRPC handler: it
/// gets the proof of its [`Rule`](Self::Rule) and the decoded argument,
/// calls the service, and returns its result.
///
/// It never sees a bare [`Caller`]: the dispatcher proves the rule first,
/// and [`run`](Self::run) takes the proof. The caller, when the operation
/// needs it, is `proof.subject().caller`.
pub trait Operation<T: Toolbox>: 'static {
    /// Its name within the toolset: lowercase words joined by `_`, so it is
    /// a JavaScript identifier and part of an MCP tool name.
    const NAME: &'static str;

    /// What it does, what it returns and what cannot be undone: all a
    /// model knows about it.
    const DESCRIPTION: &'static str;

    const EFFECT: Effect;

    /// Its argument, an object; [`NoArgs`] when it takes none.
    type Args: DeserializeOwned + JsonSchema + Send + 'static;

    /// Its result.
    type Output: Serialize + JsonSchema;

    /// What the rule is about, and whom the gate shows the operation to.
    type Scope: Locate<Self::Args, T::Ctx>;

    /// The rule the caller must satisfy on the scope's object.
    type Rule: Predicate<Action<ObjectOf<T, Self>>, Ctx = T::Ctx> + Send + Sync + 'static;

    fn run(
        toolbox: &T,
        proof: Proof<T, Self>,
        args: Self::Args,
    ) -> impl Future<Output = Result<Self::Output, ToolError>> + Send;
}

/// What a rule is about, and whom the permission gate shows an operation
/// of that rule to. Its answer depends on the scope and the rule only, so
/// the gate asks it once per pair.
pub trait Scope<C: ValidateContext>: 'static {
    type Object: Object + 'static;

    /// Whether `caller` is shown an operation guarded by `R` in this
    /// scope: whether `R` holds, or could hold for some object a call
    /// names. A caller who only has to sign in again is shown it: its
    /// refusal says what to do.
    fn shown<R>(ctx: &C, caller: &Caller) -> impl Future<Output = Result<bool, ToolError>> + Send
    where
        R: Predicate<Action<Self::Object>, Ctx = C> + Send;
}

/// How a call's argument `A` names the object of the scope.
pub trait Locate<A, C: ValidateContext>: Scope<C> {
    fn object(caller: &Caller, args: &A) -> Result<Self::Object, ToolError>;
}

/// The whole organization: the scope of a rule like `torrents.base`.
#[derive(Debug, Clone, Copy)]
pub struct OnOrganization;

impl<C> Scope<C> for OnOrganization
where
    C: ValidateContext<IoError: Into<ToolError>> + Sync,
{
    type Object = Organization;

    fn shown<R>(ctx: &C, caller: &Caller) -> impl Future<Output = Result<bool, ToolError>> + Send
    where
        R: Predicate<Action<Organization>, Ctx = C> + Send,
    {
        holds::<Organization, R>(ctx, caller, Organization)
    }
}

impl<A, C> Locate<A, C> for OnOrganization
where
    C: ValidateContext<IoError: Into<ToolError>> + Sync,
{
    fn object(_: &Caller, _: &A) -> Result<Organization, ToolError> {
        Ok(Organization)
    }
}

/// Whether `caller` satisfies `R` on `object` now, as a [`Scope`] answers
/// the gate: a caller who only has to sign in again does.
pub async fn holds<O, R>(ctx: &R::Ctx, caller: &Caller, object: O) -> Result<bool, ToolError>
where
    O: Object,
    R: Predicate<Action<O>>,
    <R::Ctx as ValidateContext>::IoError: Into<ToolError>,
{
    match prove::<_, R>(
        Action::new(caller.clone(), object),
        ctx,
        CheckOrder::Sequential,
    )
    .await
    {
        Ok(_) => Ok(true),
        Err(ValidateError::Deny(reason)) => Ok(reason == STALE_AUTHENTICATION),
        Err(ValidateError::IoError(error)) => Err(error.into()),
    }
}

/// A refused proof, in words for the model.
fn refused<E: Into<ToolError>>(error: ValidateError<E>) -> ToolError {
    match error {
        ValidateError::Deny(reason) if reason == STALE_AUTHENTICATION => {
            ToolError::step_up_required()
        }
        ValidateError::Deny(_) => ToolError::permission_denied(),
        ValidateError::IoError(error) => error.into(),
    }
}

/// The argument of an operation that takes none: whatever a transport
/// sends for it is ignored.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
pub struct NoArgs {}

/// The operations of a toolbox, in the order a model is shown them.
pub struct Operations<T>(Vec<Box<dyn Erased<T>>>);

impl<T: Toolbox> Operations<T> {
    pub fn new() -> Self {
        Self(Vec::new())
    }

    #[must_use]
    pub fn with<O: Operation<T>>(mut self) -> Self {
        self.0.push(Box::new(Op::<O>(PhantomData)));
        self
    }
}

impl<T: Toolbox> Default for Operations<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// `toolbox` as the toolset the transports run.
pub fn toolset<T: Toolbox>(toolbox: T) -> Arc<dyn Toolset> {
    let ops = T::operations().0;
    let specs = ops.iter().map(|op| op.spec()).collect();
    Arc::new(Typed {
        toolbox,
        ops,
        specs,
    })
}

/// An [`Operation`] with its types erased, so one toolbox holds many.
trait Erased<T>: Send + Sync {
    fn name(&self) -> &'static str;

    fn spec(&self) -> OpSpec;

    /// What the gate's answer depends on: the scope and the rule.
    fn gate(&self) -> TypeId;

    fn shown<'a>(&self, toolbox: &'a T, caller: &'a Caller) -> ToolFuture<'a, bool>;

    fn call<'a>(
        &self,
        toolbox: &'a T,
        caller: &'a Caller,
        args: Value,
        approver: &'a dyn Approver,
    ) -> ToolFuture<'a, Value>;
}

struct Op<O>(PhantomData<fn() -> O>);

impl<T: Toolbox, O: Operation<T>> Erased<T> for Op<O> {
    fn name(&self) -> &'static str {
        O::NAME
    }

    fn spec(&self) -> OpSpec {
        let spec = OpSpec::new(O::NAME, O::DESCRIPTION, O::EFFECT).output::<O::Output>();
        if TypeId::of::<O::Args>() == TypeId::of::<NoArgs>() {
            spec
        } else {
            spec.input::<O::Args>()
        }
    }

    fn gate(&self) -> TypeId {
        TypeId::of::<(O::Scope, O::Rule)>()
    }

    fn shown<'a>(&self, toolbox: &'a T, caller: &'a Caller) -> ToolFuture<'a, bool> {
        Box::pin(O::Scope::shown::<O::Rule>(toolbox.ctx(), caller))
    }

    fn call<'a>(
        &self,
        toolbox: &'a T,
        caller: &'a Caller,
        args: Value,
        approver: &'a dyn Approver,
    ) -> ToolFuture<'a, Value> {
        Box::pin(dispatch::<T, O>(toolbox, caller, args, approver))
    }
}

/// Run `O` in its span. A refusal is an answer to the model: the span
/// carries it, the log doesn't.
#[tracing::instrument(
    name = "Tool",
    skip_all,
    fields(
        otel.name = %format_args!("Tool:{}_{}", T::NAMESPACE, O::NAME),
        identity = %caller.subject(),
        error = tracing::field::Empty,
    )
)]
async fn dispatch<T: Toolbox, O: Operation<T>>(
    toolbox: &T,
    caller: &Caller,
    args: Value,
    approver: &dyn Approver,
) -> Result<Value, ToolError> {
    let result = prove_and_run::<T, O>(toolbox, caller, args, approver).await;
    if let Err(error) = &result {
        tracing::Span::current().record("error", tracing::field::display(error));
    }
    result
}

async fn prove_and_run<T: Toolbox, O: Operation<T>>(
    toolbox: &T,
    caller: &Caller,
    args: Value,
    approver: &dyn Approver,
) -> Result<Value, ToolError> {
    let decoded: O::Args = decode(&args)?;
    let object = O::Scope::object(caller, &decoded)?;
    let proof = prove::<_, O::Rule>(
        Action::new(caller.clone(), object),
        toolbox.ctx(),
        CheckOrder::Sequential,
    )
    .await
    .map_err(refused)?;
    approver
        .approve(OpCall {
            toolset: T::NAMESPACE,
            op: O::NAME,
            effect: O::EFFECT,
            args: &args,
        })
        .await?;
    encode(O::run(toolbox, proof, decoded).await?)
}

/// The only [`Toolset`]: a toolbox and its operations.
struct Typed<T> {
    toolbox: T,
    ops: Vec<Box<dyn Erased<T>>>,
    specs: Vec<OpSpec>,
}

impl<T> sealed::Sealed for Typed<T> {}

impl<T: Toolbox> Toolset for Typed<T> {
    fn namespace(&self) -> &'static str {
        T::NAMESPACE
    }

    fn description(&self) -> &'static str {
        T::DESCRIPTION
    }

    fn ops(&self) -> &[OpSpec] {
        &self.specs
    }

    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            let mut answers: Vec<(TypeId, bool)> = Vec::new();
            let mut names = Vec::new();
            for op in &self.ops {
                let gate = op.gate();
                let shown = match answers.iter().find(|(asked, _)| *asked == gate) {
                    Some(&(_, shown)) => shown,
                    None => {
                        let shown = op.shown(&self.toolbox, caller).await?;
                        answers.push((gate, shown));
                        shown
                    }
                };
                if shown {
                    names.push(op.name());
                }
            }
            Ok(names)
        })
    }

    fn call<'a>(
        &'a self,
        caller: &'a Caller,
        op: &'a str,
        args: Value,
        approver: &'a dyn Approver,
    ) -> ToolFuture<'a, Value> {
        match self.ops.iter().find(|candidate| candidate.name() == op) {
            Some(op) => op.call(&self.toolbox, caller, args, approver),
            None => Box::pin(async { Err(ToolError::no_such_operation()) }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rebac::{AuthMethod, Subject};
    use serde_json::json;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::SystemTime;
    use uuid::Uuid;
    use wakuwaku::proof::DeniedReason;

    static NOT_GRANTED: DeniedReason = DeniedReason("not granted");

    /// The roles the caller holds, counting the checks made of them.
    struct Roles {
        granted: Vec<&'static str>,
        checks: Arc<AtomicUsize>,
    }

    impl ValidateContext for Roles {
        type IoError = ToolError;
    }

    trait Role: 'static {
        const NAME: &'static str;
    }

    struct Reader;
    impl Role for Reader {
        const NAME: &'static str = "read";
    }

    struct Writer;
    impl Role for Writer {
        const NAME: &'static str = "write";
    }

    /// The caller holds role `R`; one that holds `stale` must sign in again.
    struct Has<R>(PhantomData<fn() -> R>);

    impl<R: Role> Predicate<Action<Organization>> for Has<R> {
        type Ctx = Roles;

        async fn check(
            _: &Action<Organization>,
            ctx: &Roles,
            _: CheckOrder,
        ) -> Result<Self, ValidateError<ToolError>> {
            ctx.checks.fetch_add(1, Ordering::SeqCst);
            if ctx.granted.contains(&"stale") {
                Err(ValidateError::Deny(STALE_AUTHENTICATION))
            } else if ctx.granted.contains(&R::NAME) {
                Ok(Self(PhantomData))
            } else {
                Err(ValidateError::Deny(NOT_GRANTED))
            }
        }
    }

    /// `list` and `get` need `read`, `remove` needs `write`.
    struct Things {
        roles: Roles,
        removed: Arc<AtomicUsize>,
    }

    impl Toolbox for Things {
        const NAMESPACE: &'static str = "things";
        const DESCRIPTION: &'static str = "Things.";
        type Ctx = Roles;

        fn ctx(&self) -> &Roles {
            &self.roles
        }

        fn operations() -> Operations<Self> {
            Operations::new()
                .with::<List>()
                .with::<Get>()
                .with::<Remove>()
        }
    }

    #[derive(Deserialize, JsonSchema)]
    struct IdArgs {
        id: u32,
    }

    struct List;

    impl Operation<Things> for List {
        const NAME: &'static str = "list";
        const DESCRIPTION: &'static str = "List.";
        const EFFECT: Effect = Effect::Read;
        type Args = NoArgs;
        type Output = Vec<u32>;
        type Scope = OnOrganization;
        type Rule = Has<Reader>;

        async fn run(_: &Things, _: Proof<Things, Self>, _: NoArgs) -> Result<Vec<u32>, ToolError> {
            Ok(vec![1])
        }
    }

    struct Get;

    impl Operation<Things> for Get {
        const NAME: &'static str = "get";
        const DESCRIPTION: &'static str = "Get.";
        const EFFECT: Effect = Effect::Read;
        type Args = IdArgs;
        type Output = u32;
        type Scope = OnOrganization;
        type Rule = Has<Reader>;

        async fn run(_: &Things, _: Proof<Things, Self>, args: IdArgs) -> Result<u32, ToolError> {
            Ok(args.id)
        }
    }

    struct Remove;

    impl Operation<Things> for Remove {
        const NAME: &'static str = "remove";
        const DESCRIPTION: &'static str = "Remove.";
        const EFFECT: Effect = Effect::Destroy;
        type Args = IdArgs;
        type Output = u32;
        type Scope = OnOrganization;
        type Rule = Has<Writer>;

        async fn run(
            things: &Things,
            _: Proof<Things, Self>,
            args: IdArgs,
        ) -> Result<u32, ToolError> {
            things.removed.fetch_add(1, Ordering::SeqCst);
            Ok(args.id)
        }
    }

    /// Records what it is asked; refuses everything when `refuse`.
    #[derive(Default)]
    struct Recorder {
        asked: Mutex<Vec<(&'static str, Effect)>>,
        refuse: bool,
    }

    impl Approver for Recorder {
        fn approve<'a>(&'a self, call: OpCall<'a>) -> ToolFuture<'a, ()> {
            self.asked.lock().unwrap().push((call.op, call.effect));
            let refuse = self.refuse;
            Box::pin(async move {
                if refuse {
                    Err(ToolError::new("not approved"))
                } else {
                    Ok(())
                }
            })
        }
    }

    struct Fixture {
        toolset: Arc<dyn Toolset>,
        checks: Arc<AtomicUsize>,
        removed: Arc<AtomicUsize>,
    }

    fn things(granted: &[&'static str]) -> Fixture {
        let checks = Arc::new(AtomicUsize::new(0));
        let removed = Arc::new(AtomicUsize::new(0));
        let toolset = toolset(Things {
            roles: Roles {
                granted: granted.to_vec(),
                checks: checks.clone(),
            },
            removed: removed.clone(),
        });
        Fixture {
            toolset,
            checks,
            removed,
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
    async fn the_gate_shows_what_the_rules_allow_asking_each_rule_once() {
        let things = things(&["read"]);
        let shown = things.toolset.permitted(&caller()).await.unwrap();
        assert_eq!(shown, ["list", "get"]);
        assert_eq!(things.checks.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_caller_who_must_sign_in_again_is_shown_the_operation_and_told_so() {
        let things = things(&["stale"]);
        let shown = things.toolset.permitted(&caller()).await.unwrap();
        assert_eq!(shown, ["list", "get", "remove"]);
        let approver = Recorder::default();
        let refused = things
            .toolset
            .call(&caller(), "remove", json!({ "id": 3 }), &approver)
            .await;
        assert_eq!(refused, Err(ToolError::step_up_required()));
        assert!(approver.asked.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_refused_rule_keeps_the_operation_from_running_and_the_approver_unasked() {
        let things = things(&["read"]);
        let approver = Recorder::default();
        let refused = things
            .toolset
            .call(&caller(), "remove", json!({ "id": 3 }), &approver)
            .await;
        assert_eq!(refused, Err(ToolError::permission_denied()));
        assert!(approver.asked.lock().unwrap().is_empty());
        assert_eq!(things.removed.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_proven_call_runs_only_once_the_approver_admits_it() {
        let things = things(&["read", "write"]);
        let refusing = Recorder {
            refuse: true,
            ..Recorder::default()
        };
        let refused = things
            .toolset
            .call(&caller(), "remove", json!({ "id": 3 }), &refusing)
            .await;
        assert_eq!(refused, Err(ToolError::new("not approved")));
        assert_eq!(
            *refusing.asked.lock().unwrap(),
            [("remove", Effect::Destroy)]
        );
        assert_eq!(things.removed.load(Ordering::SeqCst), 0);

        let admitting = Recorder::default();
        let removed = things
            .toolset
            .call(&caller(), "remove", json!({ "id": 3 }), &admitting)
            .await;
        assert_eq!(removed, Ok(json!(3)));
        assert_eq!(things.removed.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_argument_that_does_not_decode_is_refused_before_any_check() {
        let things = things(&["read", "write"]);
        let approver = Recorder::default();
        let refused = things
            .toolset
            .call(&caller(), "remove", json!({ "id": "three" }), &approver)
            .await;
        assert_eq!(refused, Err(ToolError::invalid_arguments()));
        assert_eq!(things.checks.load(Ordering::SeqCst), 0);
        assert!(approver.asked.lock().unwrap().is_empty());
    }

    #[test]
    fn an_operation_without_an_argument_has_no_input_schema() {
        let things = things(&[]);
        let inputs: Vec<(&str, bool)> = things
            .toolset
            .ops()
            .iter()
            .map(|spec| (spec.name, spec.input.is_some()))
            .collect();
        assert_eq!(inputs, [("list", false), ("get", true), ("remove", true)]);
    }
}
