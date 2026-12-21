//! What the rules of this module's operations are about: the caller
//! itself, or the group a call names.

use super::dto::ListGroupMembersArgs;
use crate::entities::db::group::GroupId;
use crate::entities::db::member::MemberId;
use crate::services::access::{GroupObject, MemberObject, SubjectObject};
use crate::services::resolver::PermissionResolver;
use ai_toolset::{Locate, Scope, ToolError, holds};
use base::ai::id;
use rebac::{Action, Caller, Subject};
use std::time::SystemTime;
use wakuwaku::proof::Predicate;

/// The caller itself, a member or a service account.
pub struct TheCaller;

impl Scope<PermissionResolver> for TheCaller {
    type Object = SubjectObject;

    fn shown<R>(
        ctx: &PermissionResolver,
        caller: &Caller,
    ) -> impl Future<Output = Result<bool, ToolError>> + Send
    where
        R: Predicate<Action<SubjectObject>, Ctx = PermissionResolver> + Send,
    {
        holds::<_, R>(ctx, caller, SubjectObject(caller.subject()))
    }
}

impl<A> Locate<A, PermissionResolver> for TheCaller {
    fn object(caller: &Caller, _: &A) -> Result<SubjectObject, ToolError> {
        Ok(SubjectObject(caller.subject()))
    }
}

/// The caller as a member. A service account is none: it is not shown the
/// operation, and a call answers `not a member`.
pub struct TheCallerMember;

/// The caller's member, unless it is a service account.
fn member(caller: &Caller) -> Option<MemberObject> {
    match caller.subject() {
        Subject::Member(id) => Some(MemberObject(MemberId(id))),
        Subject::ServiceAccount(_) => None,
    }
}

impl Scope<PermissionResolver> for TheCallerMember {
    type Object = MemberObject;

    async fn shown<R>(ctx: &PermissionResolver, caller: &Caller) -> Result<bool, ToolError>
    where
        R: Predicate<Action<MemberObject>, Ctx = PermissionResolver> + Send,
    {
        match member(caller) {
            Some(object) => holds::<_, R>(ctx, caller, object).await,
            None => Ok(false),
        }
    }
}

impl<A> Locate<A, PermissionResolver> for TheCallerMember {
    fn object(caller: &Caller, _: &A) -> Result<MemberObject, ToolError> {
        member(caller).ok_or_else(|| ToolError::new("not a member"))
    }
}

/// The group a call names. Which group that is is known only once a call
/// names it, so the gate shows the operation to a caller who counts as a
/// member of some group now, and the call proves the rule on the group.
pub struct NamedGroup;

impl Scope<PermissionResolver> for NamedGroup {
    type Object = GroupObject;

    async fn shown<R>(ctx: &PermissionResolver, caller: &Caller) -> Result<bool, ToolError>
    where
        R: Predicate<Action<GroupObject>, Ctx = PermissionResolver> + Send,
    {
        let access = ctx.access(caller.subject(), SystemTime::now()).await?;
        Ok(access.active && !access.groups.is_empty())
    }
}

impl Locate<ListGroupMembersArgs, PermissionResolver> for NamedGroup {
    fn object(_: &Caller, args: &ListGroupMembersArgs) -> Result<GroupObject, ToolError> {
        Ok(GroupObject(GroupId(id(&args.group_id)?)))
    }
}
