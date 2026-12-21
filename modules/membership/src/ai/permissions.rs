//! `permissions`: what the caller may do.

use super::dto::{HasPermissionArgs, Held, Permissions as PermissionsDto};
use super::scope::TheCaller;
use crate::permissions::ReadRoles;
use crate::services::access::{Guard, SelfOr, SubjectObject};
use crate::services::resolver::PermissionResolver;
use crate::services::role::{EffectivePermissionsView, GetEffectivePermissions, RoleService};
use ai_toolset::{Effect, NoArgs, Operation, Operations, ToolError, Toolbox};
use kanau::processor::Processor;

pub struct Permissions {
    roles: RoleService,
    resolver: PermissionResolver,
}

impl Permissions {
    pub const fn new(roles: RoleService, resolver: PermissionResolver) -> Self {
        Self { roles, resolver }
    }

    async fn effective(&self, guard: ReadOwnRoles) -> Result<EffectivePermissionsView, ToolError> {
        Ok(self
            .roles
            .process(GetEffectivePermissions { guard })
            .await?)
    }
}

impl Toolbox for Permissions {
    const NAMESPACE: &'static str = "permissions";
    const DESCRIPTION: &'static str = "What the signed-in member may do.";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new().with::<Mine>().with::<Has>()
    }
}

/// Both operations are about the caller itself, which every caller may read.
type Rule = SelfOr<ReadRoles, SubjectObject>;
type ReadOwnRoles = Guard<SubjectObject, Rule>;

/// `mine`: everything the caller holds.
struct Mine;

impl Operation<Permissions> for Mine {
    const NAME: &'static str = "mine";
    const DESCRIPTION: &'static str = "Whether the signed-in member is root or secret, its \
         organization-wide permission names, and the permissions it holds in groups.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = PermissionsDto;
    type Scope = TheCaller;
    type Rule = Rule;

    async fn run(
        permissions: &Permissions,
        guard: ReadOwnRoles,
        _: NoArgs,
    ) -> Result<PermissionsDto, ToolError> {
        Ok(PermissionsDto::from(permissions.effective(guard).await?))
    }
}

/// `has`: whether the caller holds one organization-wide permission.
struct Has;

impl Operation<Permissions> for Has {
    const NAME: &'static str = "has";
    const DESCRIPTION: &'static str = "Whether the signed-in member holds the organization-wide \
         permission of this name.";
    const EFFECT: Effect = Effect::Read;
    type Args = HasPermissionArgs;
    type Output = Held;
    type Scope = TheCaller;
    type Rule = Rule;

    async fn run(
        permissions: &Permissions,
        guard: ReadOwnRoles,
        args: HasPermissionArgs,
    ) -> Result<Held, ToolError> {
        let view = permissions.effective(guard).await?;
        Ok(Held {
            held: view.root || view.organization.contains(&args.name),
        })
    }
}
