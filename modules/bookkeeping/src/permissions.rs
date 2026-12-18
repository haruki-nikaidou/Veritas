//! The permissions this module checks. `manage-tool permissions sync`
//! writes [`PERMISSIONS`] to `membership.permission`. No built-in role holds
//! any of them: an administrator puts them in a role of the site's own, and
//! `manage-tool bookkeeping seed-role` gives the role "Spend control"
//! [`ControlBookkeeping`].

use rebac::{Access, BuiltinRole, Permission, PermissionSpec, Scope};

/// Every permission of this module.
pub const PERMISSIONS: &[PermissionSpec] = &[
    PermissionSpec::of::<UseBookkeeping>(),
    PermissionSpec::of::<ControlBookkeeping>(),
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
    UseBookkeeping,
    "bookkeeping.base",
    "Open Veritas Bookkeeping: keep accounts and transactions of your own, and see the family's public transactions."
);
permission!(
    ControlBookkeeping,
    "bookkeeping.spend_control",
    "See and change every member's accounts, transactions and recurring payments, delete categories, and manage currencies."
);
