//! `directory`: the caller, its groups and their members.

use super::dto::{GroupMembers, ListGroupMembersArgs, MyGroups, Whoami};
use crate::entities::db::group::GroupId;
use crate::entities::db::member::MemberId;
use crate::permissions::{ReadGroups, ReadMembers};
use crate::services::access::{GroupObject, IsGroupMember, MemberObject, SelfOr, SubjectObject};
use crate::services::group::{GroupService, ListFellowMembers, ListSubjectGroups};
use crate::services::member::{GetMember, MemberService};
use crate::services::page::PageRequest;
use crate::services::resolver::PermissionResolver;
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::id;
use base::rpc::guard;
use kanau::processor::Processor;
use rebac::{Caller, Subject};
use serde_json::Value;
use std::time::SystemTime;

const ME: &str = "me";
const MY_GROUPS: &str = "my_groups";
const GROUP_MEMBERS: &str = "group_members";

pub struct Directory {
    members: MemberService,
    groups: GroupService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
}

impl Directory {
    pub fn new(members: MemberService, groups: GroupService, resolver: PermissionResolver) -> Self {
        Self {
            members,
            groups,
            resolver,
            ops: vec![
                OpSpec::new(
                    ME,
                    "The signed-in member: its ID, username, display name, locale, avatar URL \
                     and birthday.",
                    Effect::Read,
                )
                .output::<Whoami>(),
                OpSpec::new(
                    MY_GROUPS,
                    "The signed-in member's groups: its direct memberships with their validity \
                     windows, and the IDs of every group it counts as a member of now (those \
                     and the groups above them).",
                    Effect::Read,
                )
                .output::<MyGroups>(),
                OpSpec::new(
                    GROUP_MEMBERS,
                    "A page of the direct members of a group the signed-in member counts as a \
                     member of, whatever their validity windows. Pass the `next` of a page as \
                     `after` for the following one.",
                    Effect::Read,
                )
                .input::<ListGroupMembersArgs>()
                .output::<GroupMembers>(),
            ],
        }
    }

    #[tracing::instrument(skip_all)]
    async fn me(&self, caller: &Caller) -> Result<Value, ToolError> {
        let Subject::Member(member) = caller.subject() else {
            return Err(ToolError::new("not a member"));
        };
        let guard = guard::<_, SelfOr<ReadMembers, MemberObject>>(
            &self.resolver,
            caller.clone(),
            MemberObject(MemberId(member)),
        )
        .await?;
        let view = self.members.process(GetMember { guard }).await?;
        encode(Whoami::from(view))
    }

    #[tracing::instrument(skip_all)]
    async fn my_groups(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = guard::<_, SelfOr<ReadGroups, SubjectObject>>(
            &self.resolver,
            caller.clone(),
            SubjectObject(caller.subject()),
        )
        .await?;
        let view = self.groups.process(ListSubjectGroups { guard }).await?;
        encode(MyGroups::from(view))
    }

    #[tracing::instrument(skip_all)]
    async fn group_members(
        &self,
        caller: &Caller,
        args: ListGroupMembersArgs,
    ) -> Result<Value, ToolError> {
        let group = GroupObject(GroupId(id(&args.group_id)?));
        let page = PageRequest {
            size: args.page_size.unwrap_or(0),
            after: args.after.as_deref().map(id).transpose()?,
        };
        let guard = guard::<_, IsGroupMember>(&self.resolver, caller.clone(), group).await?;
        let members = self
            .groups
            .process(ListFellowMembers { guard, page })
            .await?;
        encode(GroupMembers::from(members))
    }
}

impl Toolset for Directory {
    fn namespace(&self) -> &'static str {
        "directory"
    }

    fn description(&self) -> &'static str {
        "The signed-in member, its groups and their members."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    /// A caller may always read its own groups, a member its own profile.
    /// [`IsGroupMember`] is about the group the argument names: it can hold
    /// for a caller who counts as a member of some group.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            let mut ops = vec![MY_GROUPS];
            if matches!(caller.subject(), Subject::Member(_)) {
                ops.push(ME);
            }
            let access = self
                .resolver
                .access(caller.subject(), SystemTime::now())
                .await?;
            if access.active && !access.groups.is_empty() {
                ops.push(GROUP_MEMBERS);
            }
            Ok(ops)
        })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                ME => self.me(caller).await,
                MY_GROUPS => self.my_groups(caller).await,
                GROUP_MEMBERS => self.group_members(caller, decode(args)?).await,
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
