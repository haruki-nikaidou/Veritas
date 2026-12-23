//! The permissions this module checks. `manage-tool permissions sync`
//! writes [`PERMISSIONS`] to `membership.permission`. No built-in role holds
//! any of them: an administrator puts them in a role of the site's own.

use rebac::{Access, BuiltinRole, Permission, PermissionSpec, Scope};

/// Every permission of this module.
pub const PERMISSIONS: &[PermissionSpec] = &[
    PermissionSpec::of::<UseTorrents>(),
    PermissionSpec::of::<AddTorrents>(),
    PermissionSpec::of::<AddArbitraryTorrents>(),
    PermissionSpec::of::<ManageTorrents>(),
    PermissionSpec::of::<ActAsTorrentAgent>(),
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
    UseTorrents,
    "torrents.base",
    "Open the torrent manager, see every torrent and edit torrent metadata."
);
permission!(
    AddTorrents,
    "torrents.add",
    "Add torrents from the known sources, and search the private sites and download from them."
);
permission!(
    AddArbitraryTorrents,
    "torrents.add_arbitrary",
    "Add torrents from any URL, magnet link or file."
);
permission!(
    ManageTorrents,
    "torrents.manage",
    "Start, stop, change and delete torrents, change the torrent manager's categories, known sources and accounts at private sites, and change qBittorrent's preferences."
);
permission!(
    ActAsTorrentAgent,
    "torrents.agent",
    "Connect as the torrent agent. For the agent's service account only."
);
