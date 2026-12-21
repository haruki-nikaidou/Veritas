//! `applications`: the registry of the applications that sign in here.

use super::dto::{
    Application, ApplicationIdArgs, Applications as ApplicationsDto, CreateApplicationArgs,
    CreatedApplication, Deleted, ProviderInfo, RotateClientSecretArgs, RotatedClientSecret,
    UpdateApplicationArgs, protocol,
};
use crate::entities::db::application::ApplicationId;
use crate::permissions::{ReadApplications, WriteApplications};
use crate::services::application::{
    ApplicationService, CreateApplication, DeleteApplication, GetApplication, GetProviderInfo,
    ListApplications, ReadApplicationsGuard, UpdateApplication, WriteApplicationsGuard,
};
use crate::services::client_secret::{ClientSecretService, RotateClientSecret};
use crate::services::spec::ApplicationSpec;
use ai_toolset::{Effect, NoArgs, OnOrganization, Operation, Operations, ToolError, Toolbox};
use base::ai::id;
use kanau::processor::Processor;
use membership::services::access::Allowed;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use std::time::Duration;

/// The rule of the operations that read the registry.
type Read = Allowed<ReadApplications, Organization>;
/// The rule of the operations that change the registry.
type Write = Allowed<WriteApplications, Organization>;

pub struct Applications {
    applications: ApplicationService,
    secrets: ClientSecretService,
    resolver: PermissionResolver,
}

impl Applications {
    pub const fn new(
        applications: ApplicationService,
        secrets: ClientSecretService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            applications,
            secrets,
            resolver,
        }
    }
}

impl Toolbox for Applications {
    const NAMESPACE: &'static str = "applications";
    const DESCRIPTION: &'static str =
        "The applications that sign in through Veritas (OIDC, forward-auth proxy or SAML).";
    type Ctx = PermissionResolver;

    fn ctx(&self) -> &PermissionResolver {
        &self.resolver
    }

    fn operations() -> Operations<Self> {
        Operations::new()
            .with::<GetProviderInfoOp>()
            .with::<List>()
            .with::<Get>()
            .with::<Create>()
            .with::<Update>()
            .with::<Remove>()
            .with::<RotateSecret>()
    }
}

/// `provider_info`: where applications find this identity provider.
struct GetProviderInfoOp;

impl Operation<Applications> for GetProviderInfoOp {
    const NAME: &'static str = "provider_info";
    const DESCRIPTION: &'static str = "Where applications find this identity provider: the OIDC issuer and \
         endpoints, the forward-auth endpoints for reverse proxies, and the SAML \
         IdP's entity ID and endpoints.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = ProviderInfo;
    type Scope = OnOrganization;
    type Rule = Read;

    async fn run(
        applications: &Applications,
        guard: ReadApplicationsGuard,
        _: NoArgs,
    ) -> Result<ProviderInfo, ToolError> {
        let endpoints = applications
            .applications
            .process(GetProviderInfo { guard })
            .await?;
        Ok(ProviderInfo::from(endpoints))
    }
}

/// `list`: every registered application.
struct List;

impl Operation<Applications> for List {
    const NAME: &'static str = "list";
    const DESCRIPTION: &'static str = "Every application that signs in through Veritas, oldest first, with its \
         protocol settings. Client secrets are not listed.";
    const EFFECT: Effect = Effect::Read;
    type Args = NoArgs;
    type Output = ApplicationsDto;
    type Scope = OnOrganization;
    type Rule = Read;

    async fn run(
        applications: &Applications,
        guard: ReadApplicationsGuard,
        _: NoArgs,
    ) -> Result<ApplicationsDto, ToolError> {
        let views = applications
            .applications
            .process(ListApplications { guard })
            .await?;
        Ok(ApplicationsDto {
            applications: views.into_iter().map(Application::from).collect(),
        })
    }
}

/// `get`: one application.
struct Get;

impl Operation<Applications> for Get {
    const NAME: &'static str = "get";
    const DESCRIPTION: &'static str = "One application with its protocol settings. An OIDC client lists its \
         unexpired secrets, without their values.";
    const EFFECT: Effect = Effect::Read;
    type Args = ApplicationIdArgs;
    type Output = Application;
    type Scope = OnOrganization;
    type Rule = Read;

    async fn run(
        applications: &Applications,
        guard: ReadApplicationsGuard,
        args: ApplicationIdArgs,
    ) -> Result<Application, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        let view = applications
            .applications
            .process(GetApplication { guard, id })
            .await?;
        Ok(Application::from(view))
    }
}

/// `create`: register an application.
struct Create;

impl Operation<Applications> for Create {
    const NAME: &'static str = "create";
    const DESCRIPTION: &'static str = "Register an application that signs in through Veritas, with the settings \
         of exactly one protocol: `oidc` (with `client_type`), `proxy` or `saml`. \
         Only the signed-in member may use it until its access rule is changed. A \
         confidential OIDC client gets its first client secret: the client secret \
         is shown only in this result.";
    const EFFECT: Effect = Effect::Create;
    type Args = CreateApplicationArgs;
    type Output = CreatedApplication;
    type Scope = OnOrganization;
    type Rule = Write;

    async fn run(
        applications: &Applications,
        guard: WriteApplicationsGuard,
        args: CreateApplicationArgs,
    ) -> Result<CreatedApplication, ToolError> {
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let created = applications
            .applications
            .process(CreateApplication {
                guard,
                client_type: args.client_type.map(Into::into),
                spec,
            })
            .await?;
        Ok(CreatedApplication {
            application: created.application.into(),
            client_secret: created.client_secret,
        })
    }
}

/// `update`: replace an application's settings.
struct Update;

impl Operation<Applications> for Update {
    const NAME: &'static str = "update";
    const DESCRIPTION: &'static str = "Replace an application's name, URLs and protocol settings. It replaces \
         every setting; read the application first and send back what should stay. \
         The protocol and the client type cannot change.";
    const EFFECT: Effect = Effect::Update;
    type Args = UpdateApplicationArgs;
    type Output = Application;
    type Scope = OnOrganization;
    type Rule = Write;

    async fn run(
        applications: &Applications,
        guard: WriteApplicationsGuard,
        args: UpdateApplicationArgs,
    ) -> Result<Application, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let view = applications
            .applications
            .process(UpdateApplication { guard, id, spec })
            .await?;
        Ok(Application::from(view))
    }
}

/// `remove`: delete an application.
struct Remove;

impl Operation<Applications> for Remove {
    const NAME: &'static str = "remove";
    const DESCRIPTION: &'static str = "Delete an application with its protocol settings, client secrets and \
         access rule. Its members can no longer sign in to it. This cannot be \
         undone.";
    const EFFECT: Effect = Effect::Destroy;
    type Args = ApplicationIdArgs;
    type Output = Deleted;
    type Scope = OnOrganization;
    type Rule = Write;

    async fn run(
        applications: &Applications,
        guard: WriteApplicationsGuard,
        args: ApplicationIdArgs,
    ) -> Result<Deleted, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        applications
            .applications
            .process(DeleteApplication { guard, id })
            .await?;
        Ok(Deleted { deleted: true })
    }
}

/// `rotate_secret`: issue a new client secret.
struct RotateSecret;

impl Operation<Applications> for RotateSecret {
    const NAME: &'static str = "rotate_secret";
    const DESCRIPTION: &'static str = "Issue a new client secret to a confidential OIDC client. Its current \
         secret stops working after `overlap_secs` (at once by default) and every \
         older one is deleted. The client secret is shown only in this result.";
    const EFFECT: Effect = Effect::Destroy;
    type Args = RotateClientSecretArgs;
    type Output = RotatedClientSecret;
    type Scope = OnOrganization;
    type Rule = Write;

    async fn run(
        applications: &Applications,
        guard: WriteApplicationsGuard,
        args: RotateClientSecretArgs,
    ) -> Result<RotatedClientSecret, ToolError> {
        let application = ApplicationId(id(&args.application_id)?);
        let issued = applications
            .secrets
            .process(RotateClientSecret {
                guard,
                application,
                overlap: Duration::from_secs(u64::from(args.overlap_secs)),
            })
            .await?;
        Ok(RotatedClientSecret {
            secret: issued.secret.into(),
            client_secret: issued.value,
        })
    }
}
