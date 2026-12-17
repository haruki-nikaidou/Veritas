//! `permissions`: what the caller may do.

use super::dto::{GroupPermissions, Permissions as PermissionsDto};
use super::{arg, host_error, json, method, method_with, no_such_method};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::permissions::ReadRoles;
use membership::services::access::{SelfOr, SubjectObject};
use membership::services::resolver::PermissionResolver;
use membership::services::role::{EffectivePermissionsView, GetEffectivePermissions, RoleService};
use rebac::Caller;
use serde_json::Value;

pub(super) struct Permissions {
    pub(super) roles: RoleService,
    pub(super) resolver: PermissionResolver,
    pub(super) caller: Caller,
}

impl Permissions {
    async fn effective(&self) -> Result<EffectivePermissionsView, HostError> {
        let subject = SubjectObject(self.caller.subject());
        let guard = guard::<_, SelfOr<ReadRoles, SubjectObject>>(
            &self.resolver,
            self.caller.clone(),
            subject,
        )
        .await
        .map_err(host_error)?;
        self.roles
            .process(GetEffectivePermissions { guard })
            .await
            .map_err(host_error)
    }

    async fn mine(&self) -> Result<Value, HostError> {
        let view = self.effective().await?;
        json(PermissionsDto {
            root: view.root,
            secret: view.secret,
            organization: view.organization,
            groups: view
                .group
                .into_iter()
                .map(|group| GroupPermissions {
                    group_id: group.anchor.0.to_string(),
                    permissions: group.permissions,
                })
                .collect(),
        })
    }

    async fn has(&self, name: String) -> Result<Value, HostError> {
        let view = self.effective().await?;
        json(view.root || view.organization.contains(&name))
    }
}

impl HostObject for Permissions {
    fn name(&self) -> &'static str {
        "permissions"
    }

    fn description(&self) -> &'static str {
        "What the member running this script may do."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method(
                "mine",
                "Whether the member is root or secret, its organization-wide permission names, \
                 and the permissions it holds in groups.",
            ),
            method_with::<String>(
                "has",
                "Whether the member holds the organization-wide permission of this name, e.g. \
                 `torrents.add`.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "mine" => self.mine().await,
                "has" => self.has(arg(&args)?).await,
                _ => Err(no_such_method()),
            }
        })
    }
}
