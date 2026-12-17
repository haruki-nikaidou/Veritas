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
use ai_toolset::{Effect, OpSpec, ToolError, ToolFuture, Toolset, decode, encode};
use base::ai::{id, permits};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::access::Allowed;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;
use std::time::Duration;

const PROVIDER_INFO: &str = "provider_info";
const LIST: &str = "list";
const GET: &str = "get";
const CREATE: &str = "create";
const UPDATE: &str = "update";
const REMOVE: &str = "remove";
const ROTATE_SECRET: &str = "rotate_secret";

/// The rule of the operations that read the registry, and their names.
type Read = Allowed<ReadApplications, Organization>;
const READS: [&str; 3] = [PROVIDER_INFO, LIST, GET];
/// The rule of the operations that change the registry, and their names.
type Write = Allowed<WriteApplications, Organization>;
const WRITES: [&str; 4] = [CREATE, UPDATE, REMOVE, ROTATE_SECRET];

pub struct Applications {
    applications: ApplicationService,
    secrets: ClientSecretService,
    resolver: PermissionResolver,
    ops: Vec<OpSpec>,
}

impl Applications {
    pub fn new(
        applications: ApplicationService,
        secrets: ClientSecretService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            applications,
            secrets,
            resolver,
            ops: vec![
                OpSpec::new(
                    PROVIDER_INFO,
                    "Where applications find this identity provider: the OIDC issuer and \
                     endpoints, the forward-auth endpoints for reverse proxies, and the SAML \
                     IdP's entity ID and endpoints.",
                    Effect::Read,
                )
                .output::<ProviderInfo>(),
                OpSpec::new(
                    LIST,
                    "Every application that signs in through Veritas, oldest first, with its \
                     protocol settings. Client secrets are not listed.",
                    Effect::Read,
                )
                .output::<ApplicationsDto>(),
                OpSpec::new(
                    GET,
                    "One application with its protocol settings. An OIDC client lists its \
                     unexpired secrets, without their values.",
                    Effect::Read,
                )
                .input::<ApplicationIdArgs>()
                .output::<Application>(),
                OpSpec::new(
                    CREATE,
                    "Register an application that signs in through Veritas, with the settings \
                     of exactly one protocol: `oidc` (with `client_type`), `proxy` or `saml`. \
                     Only the signed-in member may use it until its access rule is changed. A \
                     confidential OIDC client gets its first client secret: the client secret \
                     is shown only in this result.",
                    Effect::Create,
                )
                .input::<CreateApplicationArgs>()
                .output::<CreatedApplication>(),
                OpSpec::new(
                    UPDATE,
                    "Replace an application's name, URLs and protocol settings. It replaces \
                     every setting; read the application first and send back what should stay. \
                     The protocol and the client type cannot change.",
                    Effect::Update,
                )
                .input::<UpdateApplicationArgs>()
                .output::<Application>(),
                OpSpec::new(
                    REMOVE,
                    "Delete an application with its protocol settings, client secrets and \
                     access rule. Its members can no longer sign in to it. This cannot be \
                     undone.",
                    Effect::Destroy,
                )
                .input::<ApplicationIdArgs>()
                .output::<Deleted>(),
                OpSpec::new(
                    ROTATE_SECRET,
                    "Issue a new client secret to a confidential OIDC client. Its current \
                     secret stops working after `overlap_secs` (at once by default) and every \
                     older one is deleted. The client secret is shown only in this result.",
                    Effect::Destroy,
                )
                .input::<RotateClientSecretArgs>()
                .output::<RotatedClientSecret>(),
            ],
        }
    }

    async fn read(&self, caller: &Caller) -> Result<ReadApplicationsGuard, ToolError> {
        Ok(guard::<_, Read>(&self.resolver, caller.clone(), Organization).await?)
    }

    async fn write(&self, caller: &Caller) -> Result<WriteApplicationsGuard, ToolError> {
        Ok(guard::<_, Write>(&self.resolver, caller.clone(), Organization).await?)
    }

    #[tracing::instrument(skip_all)]
    async fn provider_info(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = self.read(caller).await?;
        let endpoints = self.applications.process(GetProviderInfo { guard }).await?;
        encode(ProviderInfo::from(endpoints))
    }

    #[tracing::instrument(skip_all)]
    async fn list(&self, caller: &Caller) -> Result<Value, ToolError> {
        let guard = self.read(caller).await?;
        let views = self
            .applications
            .process(ListApplications { guard })
            .await?;
        encode(ApplicationsDto {
            applications: views.into_iter().map(Application::from).collect(),
        })
    }

    #[tracing::instrument(skip_all)]
    async fn get(&self, caller: &Caller, args: ApplicationIdArgs) -> Result<Value, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        let guard = self.read(caller).await?;
        let view = self
            .applications
            .process(GetApplication { guard, id })
            .await?;
        encode(Application::from(view))
    }

    #[tracing::instrument(skip_all)]
    async fn create(
        &self,
        caller: &Caller,
        args: CreateApplicationArgs,
    ) -> Result<Value, ToolError> {
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let guard = self.write(caller).await?;
        let created = self
            .applications
            .process(CreateApplication {
                guard,
                client_type: args.client_type.map(Into::into),
                spec,
            })
            .await?;
        encode(CreatedApplication {
            application: created.application.into(),
            client_secret: created.client_secret,
        })
    }

    #[tracing::instrument(skip_all)]
    async fn update(
        &self,
        caller: &Caller,
        args: UpdateApplicationArgs,
    ) -> Result<Value, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml)?,
        };
        let guard = self.write(caller).await?;
        let view = self
            .applications
            .process(UpdateApplication { guard, id, spec })
            .await?;
        encode(Application::from(view))
    }

    #[tracing::instrument(skip_all)]
    async fn remove(&self, caller: &Caller, args: ApplicationIdArgs) -> Result<Value, ToolError> {
        let id = ApplicationId(id(&args.id)?);
        let guard = self.write(caller).await?;
        self.applications
            .process(DeleteApplication { guard, id })
            .await?;
        encode(Deleted { deleted: true })
    }

    #[tracing::instrument(skip_all)]
    async fn rotate_secret(
        &self,
        caller: &Caller,
        args: RotateClientSecretArgs,
    ) -> Result<Value, ToolError> {
        let application = ApplicationId(id(&args.application_id)?);
        let guard = self.write(caller).await?;
        let issued = self
            .secrets
            .process(RotateClientSecret {
                guard,
                application,
                overlap: Duration::from_secs(u64::from(args.overlap_secs)),
            })
            .await?;
        encode(RotatedClientSecret {
            secret: issued.secret.into(),
            client_secret: issued.value,
        })
    }
}

impl Toolset for Applications {
    fn namespace(&self) -> &'static str {
        "applications"
    }

    fn description(&self) -> &'static str {
        "The applications that sign in through Veritas (OIDC, forward-auth proxy or SAML)."
    }

    fn ops(&self) -> &[OpSpec] {
        &self.ops
    }

    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>> {
        Box::pin(async move {
            let mut ops = Vec::new();
            if permits::<_, Read>(&self.resolver, caller, Organization).await? {
                ops.extend(READS);
            }
            if permits::<_, Write>(&self.resolver, caller, Organization).await? {
                ops.extend(WRITES);
            }
            Ok(ops)
        })
    }

    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value> {
        Box::pin(async move {
            match op {
                PROVIDER_INFO => self.provider_info(caller).await,
                LIST => self.list(caller).await,
                GET => self.get(caller, decode(args)?).await,
                CREATE => self.create(caller, decode(args)?).await,
                UPDATE => self.update(caller, decode(args)?).await,
                REMOVE => self.remove(caller, decode(args)?).await,
                ROTATE_SECRET => self.rotate_secret(caller, decode(args)?).await,
                _ => Err(ToolError::no_such_operation()),
            }
        })
    }
}
