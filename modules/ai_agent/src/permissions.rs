//! The permissions this module checks. `manage-tool permissions sync`
//! writes [`PERMISSIONS`] to `membership.permission`. No built-in role holds
//! any of them: an administrator puts them in a role of the site's own, and
//! `manage-tool ai-agent seed-role` creates one holding [`ControlSpend`].

use rebac::{Access, BuiltinRole, Permission, PermissionSpec, Scope};

/// Every permission of this module.
pub const PERMISSIONS: &[PermissionSpec] = &[
    PermissionSpec::of::<UseAi>(),
    PermissionSpec::of::<ControlSpend>(),
    PermissionSpec::of::<ManageAi>(),
];

/// A unit type implementing [`Permission`], documented with its description.
macro_rules! permission {
    ($ty:ident, $name:literal, $description:literal) => {
        #[doc = $description]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $ty;

        impl Permission for $ty {
            const NAME: &'static str = $name;
            const SCOPE: Scope = Scope::Organization;
            const ACCESS: Access = Access::Write;
            const DESCRIPTION: &'static str = $description;
            const DEFAULT_ROLES: &'static [BuiltinRole] = &[];
        }
    };
}

permission!(
    UseAi,
    "ai_agent.use",
    "Use AI-based applications, within the member's monthly budget, and read agents' bug reports."
);
permission!(
    ControlSpend,
    "ai_agent.spend_control",
    "Set members' AI budgets and read every member's AI usage."
);
permission!(
    ManageAi,
    "ai_agent.manage",
    "Manage AI providers, models and prices, the system prompt, the embedding model and the memory backend, and delete agents' bug reports."
);
