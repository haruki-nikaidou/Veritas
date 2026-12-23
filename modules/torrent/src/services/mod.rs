//! The services, and the rules their operations are guarded by.
//!
//! Every member-facing rule includes [`Base`]: `torrents.base` is the door to
//! the whole application.

pub mod catalog;
pub mod category;
pub mod copy;
pub mod hub;
pub mod layout;
pub mod link;
pub mod qbittorrent;
pub mod site;
pub mod source;
pub mod torrent;

use crate::permissions::{
    ActAsTorrentAgent, AddArbitraryTorrents, AddTorrents, ManageTorrents, UseTorrents,
};
use membership::services::access::{Allowed, Guard};
use rebac::Organization;
use wakuwaku::proof::{And, Or};

/// The caller holds `torrents.base`.
pub type Base = Allowed<UseTorrents, Organization>;
/// [`Base`], and `torrents.manage`.
pub type Manage = And<Base, Allowed<ManageTorrents, Organization>>;
/// [`Base`], and `torrents.add` or `torrents.add_arbitrary`.
pub type AddKnownRule =
    And<Base, Or<Allowed<AddTorrents, Organization>, Allowed<AddArbitraryTorrents, Organization>>>;
/// [`Base`], and `torrents.add_arbitrary`.
pub type AddArbitraryRule = And<Base, Allowed<AddArbitraryTorrents, Organization>>;
/// The caller holds `torrents.agent`.
pub type AgentRule = Allowed<ActAsTorrentAgent, Organization>;

pub type BaseGuard = Guard<Organization, Base>;
pub type ManageGuard = Guard<Organization, Manage>;
pub type AddKnownGuard = Guard<Organization, AddKnownRule>;
pub type AddArbitraryGuard = Guard<Organization, AddArbitraryRule>;
pub type AgentGuard = Guard<Organization, AgentRule>;
