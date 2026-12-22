//! The permissions this module checks. `manage-tool permissions sync`
//! writes [`PERMISSIONS`] to `membership.permission`. No built-in role holds
//! any of them: an administrator gives them to the members of the family,
//! and `stream.agent` to the stream agent's service account.

use rebac::{Access, BuiltinRole, Permission, PermissionSpec, Scope};

/// Every permission of this module.
pub const PERMISSIONS: &[PermissionSpec] = &[
    PermissionSpec::of::<WatchStream>(),
    PermissionSpec::of::<ManageStream>(),
    PermissionSpec::of::<ActAsStreamAgent>(),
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
    WatchStream,
    "stream.base",
    "Open the streaming platform and watch what is in its library."
);
permission!(
    ManageStream,
    "stream.manage",
    "Submit and upload videos, edit and delete titles, episodes and subtitles, and administer the platform: its queue, bucket and metadata sources."
);
permission!(
    ActAsStreamAgent,
    "stream.agent",
    "Claim and package submitted videos. For the stream agent's service account only."
);
