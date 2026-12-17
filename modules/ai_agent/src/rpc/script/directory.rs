//! `directory`: the caller, its groups and their members.

use super::{arg, host_error, json, method, method_with, no_such_method};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use base::rpc::guard;
use kanau::processor::Processor;
use mcp::rpc::http::dto::{GroupMembers, ListGroupMembersArgs, MyGroups, Whoami, id};
use membership::entities::db::group::GroupId;
use membership::entities::db::member::MemberId;
use membership::permissions::{ReadGroups, ReadMembers};
use membership::services::access::{
    GroupObject, IsGroupMember, MemberObject, SelfOr, SubjectObject,
};
use membership::services::group::{GroupService, ListFellowMembers, ListSubjectGroups};
use membership::services::member::{GetMember, MemberService};
use membership::services::page::PageRequest;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Subject};
use serde_json::Value;

pub(super) struct Directory {
    pub(super) members: MemberService,
    pub(super) groups: GroupService,
    pub(super) resolver: PermissionResolver,
    pub(super) caller: Caller,
}

impl Directory {
    async fn me(&self) -> Result<Value, HostError> {
        let Subject::Member(member) = self.caller.subject() else {
            return Err(HostError::new("not a member"));
        };
        let guard = guard::<_, SelfOr<ReadMembers, MemberObject>>(
            &self.resolver,
            self.caller.clone(),
            MemberObject(MemberId(member)),
        )
        .await
        .map_err(host_error)?;
        let view = self
            .members
            .process(GetMember { guard })
            .await
            .map_err(host_error)?;
        json(Whoami::from(view))
    }

    async fn my_groups(&self) -> Result<Value, HostError> {
        let subject = SubjectObject(self.caller.subject());
        let guard = guard::<_, SelfOr<ReadGroups, SubjectObject>>(
            &self.resolver,
            self.caller.clone(),
            subject,
        )
        .await
        .map_err(host_error)?;
        let view = self
            .groups
            .process(ListSubjectGroups { guard })
            .await
            .map_err(host_error)?;
        json(MyGroups::from(view))
    }

    async fn group_members(&self, args: ListGroupMembersArgs) -> Result<Value, HostError> {
        let group = GroupObject(GroupId(id(&args.group_id).map_err(HostError::new)?));
        let page = PageRequest {
            size: args.page_size.unwrap_or(0),
            after: args
                .after
                .as_deref()
                .map(id)
                .transpose()
                .map_err(HostError::new)?,
        };
        let guard = guard::<_, IsGroupMember>(&self.resolver, self.caller.clone(), group)
            .await
            .map_err(host_error)?;
        let members = self
            .groups
            .process(ListFellowMembers { guard, page })
            .await
            .map_err(host_error)?;
        json(GroupMembers::from(members))
    }
}

impl HostObject for Directory {
    fn name(&self) -> &'static str {
        "directory"
    }

    fn description(&self) -> &'static str {
        "The member running this script, its groups and their members."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method(
                "me",
                "The member: its ID, username, display name, locale, avatar URL and birthday.",
            ),
            method(
                "myGroups",
                "The member's direct group memberships with their validity windows, and the IDs \
                 of every group it counts as a member of now.",
            ),
            method_with::<ListGroupMembersArgs>(
                "groupMembers",
                "A page of the direct members of a group the member counts as a member of. Pass \
                 a page's `next` as `after` for the following one.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "me" => self.me().await,
                "myGroups" => self.my_groups().await,
                "groupMembers" => self.group_members(arg(&args)?).await,
                _ => Err(no_such_method()),
            }
        })
    }
}
