//! `permissions`: what the caller may do.

use super::dto::{HasPermissionArgs, Held, Permissions as PermissionsDto};
use crate::permissions::ReadRoles;
use crate::services::access::{SelfOr, SubjectObject};
use crate::services::resolver::PermissionResolver;
use crate::services::role::{EffectivePermissionsView, GetEffectivePermissions, RoleService};
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::rpc::guard;
use kanau::processor::Processor;
use rebac::Caller;
use serde_json::Value;

const MINE: &str = "mine";
const HAS: &str = "has";

pub struct Permissions {
    roles: RoleService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
}

impl Permissions {
    pub fn new(roles: RoleService, resolver: PermissionResolver) -> Self {
        Self {
            roles,
            resolver,
            ops: vec![
                OpSpec::new(
                    MINE,
                    "Whether the signed-in member is root or secret, its organization-wide \
                     permission names, and the permissions it holds in groups.",
                    Effect::Read,
                )
                .output::<PermissionsDto>(),
                OpSpec::new(
                    HAS,
                    "Whether the signed-in member holds the organization-wide permission of \
                     this name.",
                    Effect::Read,
                )
                .input::<HasPermissionArgs>()
                .output::<Held>(),
            ],
        }
    }

    async fn effective(&self, caller: &Caller) -> Result<EffectivePermissionsView, ToolError> {
        let guard = guard::<_, SelfOr<ReadRoles, SubjectObject>>(
            &self.resolver,
            caller.clone(),
            SubjectObject(caller.subject()),
        )
        .await?;
        Ok(self
            .roles
            .process(GetEffectivePermissions { guard })
            .await?)
    }

    #[tracing::instrument(skip_all)]
    async fn mine(&self, caller: &Caller) -> Result<Value, ToolError> {
        encode(PermissionsDto::from(self.effective(caller).await?))
    }

    #[tracing::instrument(skip_all)]
    async fn has(&self, caller: &Caller, args: HasPermissionArgs) -> Result<Value, ToolError> {
        let view = self.effective(caller).await?;
        encode(Held {
            held: view.root || view.organization.contains(&args.name),
        })
    }
}

impl Toolset for Permissions {
    fn namespace(&self) -> &'static str {
        "permissions"
    }

    fn description(&self) -> &'static str {
        "What the signed-in member may do."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// Both are about the caller itself, which every caller may read.
    fn permitted<'a>(&'a self, _: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async { Ok(vec![MINE, HAS]) })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                MINE => self.mine(caller).await,
                HAS => self.has(caller, decode(args)?).await,
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
