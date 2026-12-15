//! The tools of the MCP endpoint. Each is an adapter like a gRPC handler:
//! read the caller the admission put in the request, decode the arguments,
//! prove the permission, call the service, encode the result. A failure is
//! a tool error the model reads, never the reason behind an internal one.

use super::dto::{
    Application, ApplicationIdArgs, Applications, CreateApplicationArgs, CreatedApplication,
    Deleted, GroupMembers, ListGroupMembersArgs, MyGroups, ProviderInfo, RotateClientSecretArgs,
    RotatedClientSecret, UpdateApplicationArgs, Whoami, id, protocol,
};
use axum::http::request::Parts;
use base::Error;
use base::rpc::guard;
use connection::entities::db::application::ApplicationId;
use connection::permissions::{ReadApplications, WriteApplications};
use connection::services::application::{
    ApplicationService, CreateApplication, DeleteApplication, GetApplication, GetProviderInfo,
    ListApplications, ReadApplicationsGuard, UpdateApplication, WriteApplicationsGuard,
};
use connection::services::client_secret::{ClientSecretService, RotateClientSecret};
use connection::services::spec::ApplicationSpec;
use kanau::processor::Processor;
use membership::entities::db::group::GroupId;
use membership::entities::db::member::MemberId;
use membership::permissions::{ReadGroups, ReadMembers};
use membership::services::access::{
    Allowed, GroupObject, IsGroupMember, MemberObject, SelfOr, SubjectObject,
};
use membership::services::group::{GroupService, ListFellowMembers, ListSubjectGroups};
use membership::services::member::{GetMember, MemberService};
use membership::services::page::PageRequest;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization, Subject};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::service::RequestContext;
use rmcp::{Json, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use std::sync::Arc;
use std::time::Duration;

/// The tools, run as the caller of each request.
#[derive(Clone)]
pub(super) struct VeritasTools {
    members: MemberService,
    groups: GroupService,
    applications: ApplicationService,
    secrets: ClientSecretService,
    resolver: PermissionResolver,
    /// Built once: every request clones the tools.
    tool_router: Arc<ToolRouter<Self>>,
}

/// The caller the admission authenticated.
fn caller(ctx: &RequestContext<RoleServer>) -> Result<Caller, String> {
    ctx.extensions
        .get::<Parts>()
        .and_then(|parts| parts.extensions.get::<Caller>())
        .cloned()
        .ok_or_else(|| "no authenticated caller".to_owned())
}

/// The member `caller` is.
fn member(caller: &Caller) -> Result<MemberId, String> {
    match caller.subject() {
        Subject::Member(id) => Ok(MemberId(id)),
        Subject::ServiceAccount(_) => Err("not a member".to_owned()),
    }
}

/// What a tool tells the model about `error`.
fn tool_error(error: Error) -> String {
    match error {
        Error::PermissionsDenied => "permission denied",
        Error::InvalidInput => "invalid input",
        Error::NotFound => "not found",
        Error::StepUpRequired => "this operation needs a recent sign-in",
        error => {
            tracing::error!(%error, "an MCP tool failed");
            "internal error"
        }
    }
    .to_owned()
}

impl VeritasTools {
    async fn read(&self, caller: Caller) -> Result<ReadApplicationsGuard, String> {
        guard::<_, Allowed<ReadApplications, Organization>>(&self.resolver, caller, Organization)
            .await
            .map_err(tool_error)
    }

    async fn write(&self, caller: Caller) -> Result<WriteApplicationsGuard, String> {
        guard::<_, Allowed<WriteApplications, Organization>>(&self.resolver, caller, Organization)
            .await
            .map_err(tool_error)
    }
}

#[tool_router]
impl VeritasTools {
    pub(super) fn new(
        members: MemberService,
        groups: GroupService,
        applications: ApplicationService,
        secrets: ClientSecretService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            members,
            groups,
            applications,
            secrets,
            resolver,
            tool_router: Arc::new(Self::tool_router()),
        }
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "The signed-in member: its ID, username, display name, locale, avatar URL and birthday.",
        annotations(read_only_hint = true)
    )]
    async fn whoami(&self, ctx: RequestContext<RoleServer>) -> Result<Json<Whoami>, String> {
        let caller = caller(&ctx)?;
        let member = member(&caller)?;
        let guard = guard::<_, SelfOr<ReadMembers, MemberObject>>(
            &self.resolver,
            caller,
            MemberObject(member),
        )
        .await
        .map_err(tool_error)?;
        let view = self
            .members
            .process(GetMember { guard })
            .await
            .map_err(tool_error)?;
        Ok(Json(view.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "The signed-in member's groups: its direct memberships with their validity windows, and the IDs of every group it counts as a member of now (those and the groups above them).",
        annotations(read_only_hint = true)
    )]
    async fn list_my_groups(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<Json<MyGroups>, String> {
        let caller = caller(&ctx)?;
        let subject = SubjectObject(caller.subject());
        let guard = guard::<_, SelfOr<ReadGroups, SubjectObject>>(&self.resolver, caller, subject)
            .await
            .map_err(tool_error)?;
        let view = self
            .groups
            .process(ListSubjectGroups { guard })
            .await
            .map_err(tool_error)?;
        Ok(Json(view.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "A page of the direct members of a group the signed-in member counts as a member of, whatever their validity windows. Pass the `next` of a page as `after` for the following one.",
        annotations(read_only_hint = true)
    )]
    async fn list_group_members(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ListGroupMembersArgs>,
    ) -> Result<Json<GroupMembers>, String> {
        let caller = caller(&ctx)?;
        let group = GroupObject(GroupId(id(&args.group_id)?));
        let page = PageRequest {
            size: args.page_size.unwrap_or(0),
            after: args.after.as_deref().map(id).transpose()?,
        };
        let guard = guard::<_, IsGroupMember>(&self.resolver, caller, group)
            .await
            .map_err(tool_error)?;
        let members = self
            .groups
            .process(ListFellowMembers { guard, page })
            .await
            .map_err(tool_error)?;
        Ok(Json(members.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Where applications find this identity provider: the OIDC issuer and endpoints, the forward-auth endpoints for reverse proxies, and the SAML IdP's entity ID and endpoints.",
        annotations(read_only_hint = true)
    )]
    async fn get_provider_info(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<Json<ProviderInfo>, String> {
        let guard = self.read(caller(&ctx)?).await?;
        let endpoints = self
            .applications
            .process(GetProviderInfo { guard })
            .await
            .map_err(tool_error)?;
        Ok(Json(endpoints.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Every application that signs in through Veritas, oldest first, with its protocol settings. Client secrets are not listed.",
        annotations(read_only_hint = true)
    )]
    async fn list_applications(
        &self,
        ctx: RequestContext<RoleServer>,
    ) -> Result<Json<Applications>, String> {
        let guard = self.read(caller(&ctx)?).await?;
        let views = self
            .applications
            .process(ListApplications { guard })
            .await
            .map_err(tool_error)?;
        Ok(Json(Applications {
            applications: views.into_iter().map(Application::from).collect(),
        }))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "One application with its protocol settings. An OIDC client lists its unexpired secrets, without their values.",
        annotations(read_only_hint = true)
    )]
    async fn get_application(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ApplicationIdArgs>,
    ) -> Result<Json<Application>, String> {
        let id = ApplicationId(id(&args.id)?);
        let guard = self.read(caller(&ctx)?).await?;
        let view = self
            .applications
            .process(GetApplication { guard, id })
            .await
            .map_err(tool_error)?;
        Ok(Json(view.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Register an application that signs in through Veritas, with the settings of exactly one protocol: `oidc` (with `client_type`), `proxy` or `saml`. Only the signed-in member may use it until its access rule is changed. A confidential OIDC client gets its first client secret: the client secret is shown only in this result."
    )]
    async fn create_application(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<CreateApplicationArgs>,
    ) -> Result<Json<CreatedApplication>, String> {
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let guard = self.write(caller(&ctx)?).await?;
        let created = self
            .applications
            .process(CreateApplication {
                guard,
                client_type: args.client_type.map(Into::into),
                spec,
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(CreatedApplication {
            application: created.application.into(),
            client_secret: created.client_secret,
        }))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Replace an application's name, URLs and protocol settings. It replaces every setting; read the application first and send back what should stay. The protocol and the client type cannot change.",
        annotations(destructive_hint = false, idempotent_hint = true)
    )]
    async fn update_application(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<UpdateApplicationArgs>,
    ) -> Result<Json<Application>, String> {
        let id = ApplicationId(id(&args.id)?);
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let guard = self.write(caller(&ctx)?).await?;
        let view = self
            .applications
            .process(UpdateApplication { guard, id, spec })
            .await
            .map_err(tool_error)?;
        Ok(Json(view.into()))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Delete an application with its protocol settings, client secrets and access rule. Its members can no longer sign in to it. This cannot be undone.",
        annotations(destructive_hint = true)
    )]
    async fn delete_application(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<ApplicationIdArgs>,
    ) -> Result<Json<Deleted>, String> {
        let id = ApplicationId(id(&args.id)?);
        let guard = self.write(caller(&ctx)?).await?;
        self.applications
            .process(DeleteApplication { guard, id })
            .await
            .map_err(tool_error)?;
        Ok(Json(Deleted { deleted: true }))
    }

    #[tracing::instrument(skip_all)]
    #[tool(
        description = "Issue a new client secret to a confidential OIDC client. Its current secret stops working after `overlap_secs` (at once by default) and every older one is deleted. The client secret is shown only in this result.",
        annotations(destructive_hint = true)
    )]
    async fn rotate_client_secret(
        &self,
        ctx: RequestContext<RoleServer>,
        Parameters(args): Parameters<RotateClientSecretArgs>,
    ) -> Result<Json<RotatedClientSecret>, String> {
        let application = ApplicationId(id(&args.application_id)?);
        let guard = self.write(caller(&ctx)?).await?;
        let issued = self
            .secrets
            .process(RotateClientSecret {
                guard,
                application,
                overlap: Duration::from_secs(u64::from(args.overlap_secs)),
            })
            .await
            .map_err(tool_error)?;
        Ok(Json(RotatedClientSecret {
            secret: issued.secret.into(),
            client_secret: issued.value,
        }))
    }
}

#[tool_handler(
    router = self.tool_router,
    name = "veritas",
    instructions = "Veritas: the signed-in member's groups, and the registry of applications that sign in through Veritas."
)]
impl ServerHandler for VeritasTools {}
