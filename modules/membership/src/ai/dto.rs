//! The arguments and results of the operations, and their conversions from
//! the domain types of the services. IDs are UUID strings and times RFC 3339
//! UTC strings.

use crate::services::group::{GroupMembershipView, SubjectGroupsView};
use crate::services::member::MemberView;
use crate::services::page::Page;
use crate::services::role::EffectivePermissionsView;
use base::ai::rfc3339;
use rebac::Subject;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The signed-in member.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Whoami {
    pub member_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Unset: the site default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// An absolute `https` URL of the member's picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub birthday: Option<String>,
}

impl From<MemberView> for Whoami {
    fn from(member: MemberView) -> Self {
        Self {
            member_id: member.id.0.to_string(),
            username: member.username,
            display_name: member.display_name,
            locale: member.locale,
            avatar_url: member.avatar_url,
            birthday: member.birthday.map(|birthday| birthday.to_string()),
        }
    }
}

/// The caller's groups.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MyGroups {
    /// The direct memberships, whatever their validity windows.
    pub groups: Vec<MyGroup>,
    /// Every group the caller counts as a member of now: those of the
    /// memberships open now, and every group above them.
    pub effective_group_ids: Vec<String>,
}

/// A direct membership of the caller.
#[derive(Debug, Serialize, JsonSchema)]
pub struct MyGroup {
    pub group_id: String,
    pub slug: String,
    pub name: String,
    /// When the membership starts to count; unset: it always has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<String>,
    /// When the membership stops counting; unset: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
}

impl From<SubjectGroupsView> for MyGroups {
    fn from(view: SubjectGroupsView) -> Self {
        Self {
            groups: view
                .direct
                .into_iter()
                .map(|membership| {
                    let (slug, name) = membership
                        .names
                        .map(|names| (names.group_slug, names.group_name))
                        .unwrap_or_default();
                    MyGroup {
                        group_id: membership.group_id.0.to_string(),
                        slug,
                        name,
                        valid_from: membership.window.from.map(rfc3339),
                        valid_until: membership.window.until.map(rfc3339),
                    }
                })
                .collect(),
            effective_group_ids: view
                .effective
                .into_iter()
                .map(|group| group.0.to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct ListGroupMembersArgs {
    /// The ID of a group the caller is a member of.
    pub group_id: String,
    /// At most 200; unset: 50.
    pub page_size: Option<u32>,
    /// The `next` of the previous page; unset: the first page.
    pub after: Option<String>,
}

/// A page of a group's direct memberships.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GroupMembers {
    pub members: Vec<GroupMember>,
    /// The `after` of the next page; unset on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SubjectKind {
    Member,
    ServiceAccount,
}

/// A direct membership of a group.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GroupMember {
    pub subject_kind: SubjectKind,
    pub subject_id: String,
    /// Unset while an invited member has not picked one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// When the membership starts to count; unset: it always has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<String>,
    /// When the membership stops counting; unset: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
}

impl From<Page<GroupMembershipView>> for GroupMembers {
    fn from(page: Page<GroupMembershipView>) -> Self {
        Self {
            next: page.next.map(|id| id.to_string()),
            members: page
                .items
                .into_iter()
                .map(|membership| {
                    let (subject_kind, subject_id) = match membership.subject {
                        Subject::Member(id) => (SubjectKind::Member, id),
                        Subject::ServiceAccount(id) => (SubjectKind::ServiceAccount, id),
                    };
                    let (username, display_name) = membership
                        .names
                        .map(|names| (names.username, names.display_name))
                        .unwrap_or_default();
                    GroupMember {
                        subject_kind,
                        subject_id: subject_id.to_string(),
                        username,
                        display_name,
                        valid_from: membership.window.from.map(rfc3339),
                        valid_until: membership.window.until.map(rfc3339),
                    }
                })
                .collect(),
        }
    }
}

/// What the caller may do now.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Permissions {
    /// Root passes every check.
    pub root: bool,
    /// Secret passes every read check.
    pub secret: bool,
    /// Organization-wide permission names, sorted.
    pub organization: Vec<String>,
    pub groups: Vec<GroupPermissions>,
}

/// The permissions held in a group and the groups under it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GroupPermissions {
    pub group_id: String,
    pub permissions: Vec<String>,
}

impl From<EffectivePermissionsView> for Permissions {
    fn from(view: EffectivePermissionsView) -> Self {
        Self {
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
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct HasPermissionArgs {
    /// The name of an organization-wide permission, e.g. `torrents.add`.
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Held {
    pub held: bool,
}
