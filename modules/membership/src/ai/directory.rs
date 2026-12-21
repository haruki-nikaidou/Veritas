//! `directory`: the caller, its groups and their members.

use super::dto::{
    GroupMembers as GroupMembersDto, ListGroupMembersArgs, MyGroups as MyGroupsDto, Whoami,
};
use super::scope::{NamedGroup, TheCaller, TheCallerMember};
use crate::permissions::{ReadGroups, ReadMembers};
use crate::services::access::{
    GroupObject, Guard, IsGroupMember, MemberObject, SelfOr, SubjectObject,
};
use crate::services::group::{GroupService, ListFellowMembers, ListSubjectGroups};
use crate::services::member::{GetMember, MemberService};
use crate::services::page::PageRequest;
use crate::services::resolver::PermissionResolver;
use ai_toolset::{Effect, NoArgs, Operation, Operations, ToolError, Toolbox};
use base::ai::id;
use kanau::processor::Processor;

pub struct Directory {
    members: MemberService,
    groups: GroupService,
    resolver: PermissionResolver,
}

impl Directory {
    pub const fn new(
        members: MemberService,
        groups: GroupService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            members,
            groups,
            resolver,
        }
    }
}

impl Toolbox for Directory {
    const NAMESPACE: &'static str = "directory";
    const DESCRIPTION: &'static str = "The signed-in member, its groups and their members.";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<Me>()
            .with::<MyGroups>()
            .with::<GroupMembers>()
    }
}

/// `me`: the caller's own profile, for a member.
struct Me;

type MeRule = SelfOr<ReadMembers, MemberObject>;

impl Operation<Directory> for Me {
    const NAME: &'static str = "me";
    const DESCRIPTION: &'static str = "The signed-in member: its ID, username, display name, \
         locale, avatar URL and birthday.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = Whoami;
    type Scope = TheCallerMember;
    type Rule = MeRule;

    async fn run(
        directory: &Directory,
        guard: Guard<MemberObject, MeRule>,
        _: NoArgs,
    ) -> Result<Whoami, ToolError> {
        let view = directory.members.process(GetMember { guard }).await?;
        Ok(Whoami::from(view))
    }
}

/// `my_groups`: the caller's own groups, for every caller.
struct MyGroups;

type MyGroupsRule = SelfOr<ReadGroups, SubjectObject>;

impl Operation<Directory> for MyGroups {
    const NAME: &'static str = "my_groups";
    const DESCRIPTION: &'static str = "The signed-in member's groups: its direct memberships \
         with their validity windows, and the IDs of every group it counts as a member of now \
         (those and the groups above them).";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = MyGroupsDto;
    type Scope = TheCaller;
    type Rule = MyGroupsRule;

    async fn run(
        directory: &Directory,
        guard: Guard<SubjectObject, MyGroupsRule>,
        _: NoArgs,
    ) -> Result<MyGroupsDto, ToolError> {
        let view = directory
            .groups
            .process(ListSubjectGroups { guard })
            .await?;
        Ok(MyGroupsDto::from(view))
    }
}

/// `group_members`: a page of a group the caller counts as a member of.
struct GroupMembers;

impl Operation<Directory> for GroupMembers {
    const NAME: &'static str = "group_members";
    const DESCRIPTION: &'static str = "A page of the direct members of a group the signed-in \
         member counts as a member of, whatever their validity windows. Pass the `next` of a \
         page as `after` for the following one.";
    const EFFECT: Effect = Effect::Read;
    type Args = ListGroupMembersArgs;
    type Output = GroupMembersDto;
    type Scope = NamedGroup;
    type Rule = IsGroupMember;

    async fn run(
        directory: &Directory,
        guard: Guard<GroupObject, IsGroupMember>,
        args: ListGroupMembersArgs,
    ) -> Result<GroupMembersDto, ToolError> {
        let page = PageRequest {
            size: args.page_size.unwrap_or(0),
            after: args.after.as_deref().map(id).transpose()?,
        };
        let members = directory
            .groups
            .process(ListFellowMembers { guard, page })
            .await?;
        Ok(GroupMembersDto::from(members))
    }
}
