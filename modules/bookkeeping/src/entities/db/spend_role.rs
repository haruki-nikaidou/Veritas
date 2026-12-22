//! The custom role "Spend control", which `manage-tool bookkeeping
//! seed-role` gives `bookkeeping.spend_control`: the role `manage-tool
//! ai-agent seed-role` creates too, so both commands converge on one role.
//! It lives in `membership`'s tables and is changed with `membership`'s own
//! queries; this module only makes sure it exists and holds the permission.

use crate::permissions::ControlBookkeeping;
use membership::entities::db::permission::Scope;
use membership::entities::db::role::{
    InsertCustomRole, InsertRolePermissions, ListRoles, PermissionsOfRole, RoleEntity, RoleId,
    RoleKind, RolePermissionEntity,
};
use rebac::Permission;
use sqlx::PgConnection;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Execute, Query, Read, Write};

/// The role's name: the same as `ai_agent`'s.
pub const SPEND_CONTROL_ROLE_NAME: &str = "Spend control";
/// The role's description, when this module creates it.
pub const SPEND_CONTROL_ROLE_DESCRIPTION: &str =
    "Manage members' spending: AI budgets and the family's books.";

/// What [`EnsureSpendControlRole`] found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedOutcome {
    /// The role did not exist; it does now, with the permission.
    Created,
    /// The role existed without the permission; it holds it now.
    PermissionAttached,
    /// The role existed with the permission; nothing changed.
    AlreadyPresent,
    /// A role of the name exists that is not an organization custom role;
    /// nothing changed.
    NameHeldByOtherRole,
}

/// Make sure the organization custom role [`SPEND_CONTROL_ROLE_NAME`]
/// exists and holds `bookkeeping.spend_control`, creating it as `id` if
/// needed. Running it again converges. Fails with a foreign key violation
/// while the permission is not synced to `membership.permission`.
#[derive(Debug, Clone, Copy)]
pub struct EnsureSpendControlRole {
    pub id: RoleId,
}

impl Query for EnsureSpendControlRole {
    type Effect = (
        Read<RoleEntity>,
        Write<RoleEntity>,
        Read<RolePermissionEntity>,
        Write<RolePermissionEntity>,
    );
}

impl Execute<PgSource> for EnsureSpendControlRole {
    type Output = SeedOutcome;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:EnsureSpendControlRole", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let roles = ListRoles.execute(&mut *conn).await?;
        let (role, created) = match roles
            .into_iter()
            .find(|role| role.name == SPEND_CONTROL_ROLE_NAME)
        {
            Some(role) if role.kind == RoleKind::Custom && role.scope == Scope::Organization => {
                (role, false)
            }
            Some(_) => return Ok(SeedOutcome::NameHeldByOtherRole),
            None => {
                let role = InsertCustomRole {
                    id: self.id,
                    scope: Scope::Organization,
                    name: SPEND_CONTROL_ROLE_NAME.to_owned(),
                    description: SPEND_CONTROL_ROLE_DESCRIPTION.to_owned(),
                }
                .execute(&mut *conn)
                .await?;
                (role, true)
            }
        };
        let held = PermissionsOfRole { role: role.id }
            .execute(&mut *conn)
            .await?;
        if held.iter().any(|name| name.0 == ControlBookkeeping::NAME) {
            return Ok(SeedOutcome::AlreadyPresent);
        }
        InsertRolePermissions {
            role: role.id,
            scope: role.scope,
            role_kind: role.kind,
            names: vec![ControlBookkeeping::NAME.to_owned()],
        }
        .execute(&mut *conn)
        .await?;
        Ok(if created {
            SeedOutcome::Created
        } else {
            SeedOutcome::PermissionAttached
        })
    }
}
