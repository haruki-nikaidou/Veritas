//! `app.membership.api.MemberService`.

use super::convert;
use crate::permissions::{ChangeUsername, ReadMembers, WriteMembers};
use crate::services::access::{Allowed, MemberObject, SelfOr};
use crate::services::member::{
    AddContactAddress, ChangeMemberUsername, ContactAddressId, CreateMember, DeleteMember,
    GetMember, ListMembers, MemberDraft, MemberId, MemberService, ReinstateMember,
    RemoveContactAddress, RestoreMember, SetNotificationContactAddress, SetPrimaryContactAddress,
    SuspendMember, UpdateMemberProfile,
};
use crate::services::resolver::PermissionResolver;
use crate::utils::profile::{VALID_AVATAR_URL, parse_date};
use crate::utils::text::{VALID_DISPLAY_NAME, VALID_LOCALE, VALID_USERNAME};
use app_protobuf::membership::api as pb;
use app_protobuf::membership::api::member_service_server::MemberService as MemberApi;
use base::Error;
use base::rpc::guard;
use kanau::processor::Processor;
use rebac::{Organization, Subject};
use tonic::{Request, Response, Status};

/// The member directory over gRPC.
#[derive(Clone)]
pub struct MemberRpc {
    members: MemberService,
    resolver: PermissionResolver,
}

impl MemberRpc {
    pub const fn new(members: MemberService, resolver: PermissionResolver) -> Self {
        Self { members, resolver }
    }
}

fn member_id(text: &str) -> Result<MemberId, Error> {
    base::rpc::convert::uuid(text).map(MemberId)
}

type WriteGuard = Allowed<WriteMembers, MemberObject>;
type SelfWriteGuard = SelfOr<WriteMembers, MemberObject>;

#[tonic::async_trait]
impl MemberApi for MemberRpc {
    #[tracing::instrument(name = "grpc:MemberService.CreateMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn create_member(
        &self,
        request: Request<pb::CreateMemberRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.into_inner();
        let email = match req.email {
            Some(address) => Some((convert::email(address)?, req.email_verified)),
            None if req.email_verified => return Err(Error::InvalidInput.into()),
            None => None,
        };
        let draft = MemberDraft {
            username: convert::verified(&VALID_USERNAME, req.username)?,
            display_name: convert::verified(&VALID_DISPLAY_NAME, req.display_name)?,
            locale: req
                .locale
                .map(|locale| convert::verified(&VALID_LOCALE, locale))
                .transpose()?,
            email,
        };
        let guard =
            guard::<_, Allowed<WriteMembers, Organization>>(&self.resolver, caller, Organization)
                .await?;
        let member = self.members.process(CreateMember { guard, draft }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.GetMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_member(
        &self,
        request: Request<pb::GetMemberRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = member_id(&request.get_ref().member_id)?;
        let guard =
            guard::<_, SelfOr<ReadMembers, MemberObject>>(&self.resolver, caller, MemberObject(id))
                .await?;
        let member = self.members.process(GetMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.GetSelf", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_self(
        &self,
        request: Request<pb::GetSelfRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let Subject::Member(id) = caller.subject() else {
            return Err(Error::InvalidInput.into());
        };
        let guard = guard::<_, SelfOr<ReadMembers, MemberObject>>(
            &self.resolver,
            caller,
            MemberObject(MemberId(id)),
        )
        .await?;
        let member = self.members.process(GetMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.ListMembers", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_members(
        &self,
        request: Request<pb::ListMembersRequest>,
    ) -> Result<Response<pb::ListMembersResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.into_inner();
        let page = convert::page(req.page.as_ref())?;
        let state = req.state.map(convert::member_state).transpose()?;
        let query = Some(req.query).filter(|query| !query.is_empty());
        let guard =
            guard::<_, Allowed<ReadMembers, Organization>>(&self.resolver, caller, Organization)
                .await?;
        let page = self
            .members
            .process(ListMembers {
                guard,
                page,
                state,
                query,
            })
            .await?;
        let next_page_token = convert::next_page_token(&page);
        Ok(Response::new(pb::ListMembersResponse {
            members: page.items.into_iter().map(convert::member).collect(),
            next_page_token,
        }))
    }

    #[tracing::instrument(name = "grpc:MemberService.UpdateMemberProfile", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn update_member_profile(
        &self,
        request: Request<pb::UpdateMemberProfileRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.into_inner();
        let id = member_id(&req.member_id)?;
        let display_name = req
            .display_name
            .map(|name| convert::verified(&VALID_DISPLAY_NAME, name))
            .transpose()?;
        // `""` resets the locale to the site default.
        let locale = match req.locale {
            None => None,
            Some(locale) if locale.is_empty() => Some(None),
            Some(locale) => Some(Some(convert::verified(&VALID_LOCALE, locale)?)),
        };
        // `""` clears the avatar or the birthday.
        let avatar_url = match req.avatar_url {
            None => None,
            Some(url) if url.is_empty() => Some(None),
            Some(url) => Some(Some(convert::verified(&VALID_AVATAR_URL, url)?)),
        };
        let birthday = match req.birthday.as_deref() {
            None => None,
            Some("") => Some(None),
            Some(text) => Some(Some(parse_date(text).ok_or(Error::InvalidInput)?)),
        };
        let guard = guard::<_, SelfWriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self
            .members
            .process(UpdateMemberProfile {
                guard,
                display_name,
                locale,
                avatar_url,
                birthday,
            })
            .await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.ChangeMemberUsername", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn change_member_username(
        &self,
        request: Request<pb::ChangeMemberUsernameRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.into_inner();
        let id = member_id(&req.member_id)?;
        let username = convert::verified(&VALID_USERNAME, req.username)?;
        let guard = guard::<_, SelfOr<ChangeUsername, MemberObject>>(
            &self.resolver,
            caller,
            MemberObject(id),
        )
        .await?;
        let member = self
            .members
            .process(ChangeMemberUsername { guard, username })
            .await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.SuspendMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn suspend_member(
        &self,
        request: Request<pb::MemberIdRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = member_id(&request.get_ref().member_id)?;
        let guard = guard::<_, WriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self.members.process(SuspendMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.ReinstateMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn reinstate_member(
        &self,
        request: Request<pb::MemberIdRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = member_id(&request.get_ref().member_id)?;
        let guard = guard::<_, WriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self.members.process(ReinstateMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.DeleteMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_member(
        &self,
        request: Request<pb::MemberIdRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = member_id(&request.get_ref().member_id)?;
        let guard = guard::<_, WriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self.members.process(DeleteMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.RestoreMember", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn restore_member(
        &self,
        request: Request<pb::MemberIdRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = member_id(&request.get_ref().member_id)?;
        let guard = guard::<_, WriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self.members.process(RestoreMember { guard }).await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.AddContactAddress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn add_contact_address(
        &self,
        request: Request<pb::AddContactAddressRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.into_inner();
        let id = member_id(&req.member_id)?;
        let address = convert::email(req.address)?;
        let guard = guard::<_, SelfWriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self
            .members
            .process(AddContactAddress {
                guard,
                address,
                verified: req.verified,
            })
            .await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.RemoveContactAddress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn remove_contact_address(
        &self,
        request: Request<pb::ContactAddressRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.get_ref();
        let id = member_id(&req.member_id)?;
        let address = ContactAddressId(base::rpc::convert::uuid(&req.contact_address_id)?);
        let guard = guard::<_, SelfWriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self
            .members
            .process(RemoveContactAddress { guard, address })
            .await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.SetPrimaryContactAddress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_primary_contact_address(
        &self,
        request: Request<pb::ContactAddressRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.get_ref();
        let id = member_id(&req.member_id)?;
        let address = ContactAddressId(base::rpc::convert::uuid(&req.contact_address_id)?);
        let guard = guard::<_, SelfWriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self
            .members
            .process(SetPrimaryContactAddress { guard, address })
            .await?;
        Ok(Response::new(convert::member(member)))
    }

    #[tracing::instrument(name = "grpc:MemberService.SetNotificationContactAddress", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn set_notification_contact_address(
        &self,
        request: Request<pb::SetNotificationContactAddressRequest>,
    ) -> Result<Response<pb::Member>, Status> {
        let caller = base::rpc::caller(&request)?;
        let req = request.get_ref();
        let id = member_id(&req.member_id)?;
        let address =
            convert::optional_uuid(req.contact_address_id.as_deref())?.map(ContactAddressId);
        let guard = guard::<_, SelfWriteGuard>(&self.resolver, caller, MemberObject(id)).await?;
        let member = self
            .members
            .process(SetNotificationContactAddress { guard, address })
            .await?;
        Ok(Response::new(convert::member(member)))
    }
}
