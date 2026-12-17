//! `applications`: the applications that sign in through Veritas.

use super::{arg, host_error, json, method, method_with, no_such_method};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use base::rpc::guard;
use connection::entities::db::application::ApplicationId;
use connection::permissions::{ReadApplications, WriteApplications};
use connection::services::application::{
    ApplicationService, CreateApplication, DeleteApplication, GetApplication, ListApplications,
    ReadApplicationsGuard, UpdateApplication, WriteApplicationsGuard,
};
use connection::services::spec::ApplicationSpec;
use kanau::processor::Processor;
use mcp::rpc::http::dto::{
    Application, ApplicationIdArgs, Applications as ApplicationsDto, CreateApplicationArgs,
    CreatedApplication, Deleted, UpdateApplicationArgs, id, protocol,
};
use membership::services::access::Allowed;
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization};
use serde_json::Value;

pub(super) struct Applications {
    pub(super) applications: ApplicationService,
    pub(super) resolver: PermissionResolver,
    pub(super) caller: Caller,
}

/// The application ID `text`.
fn application_id(text: &str) -> Result<ApplicationId, HostError> {
    id(text).map(ApplicationId).map_err(HostError::new)
}

impl Applications {
    async fn read(&self) -> Result<ReadApplicationsGuard, HostError> {
        guard::<_, Allowed<ReadApplications, Organization>>(
            &self.resolver,
            self.caller.clone(),
            Organization,
        )
        .await
        .map_err(host_error)
    }

    async fn write(&self) -> Result<WriteApplicationsGuard, HostError> {
        guard::<_, Allowed<WriteApplications, Organization>>(
            &self.resolver,
            self.caller.clone(),
            Organization,
        )
        .await
        .map_err(host_error)
    }

    async fn list(&self) -> Result<Value, HostError> {
        let guard = self.read().await?;
        let views = self
            .applications
            .process(ListApplications { guard })
            .await
            .map_err(host_error)?;
        json(ApplicationsDto {
            applications: views.into_iter().map(Application::from).collect(),
        })
    }

    async fn get(&self, args: ApplicationIdArgs) -> Result<Value, HostError> {
        let id = application_id(&args.id)?;
        let guard = self.read().await?;
        let view = self
            .applications
            .process(GetApplication { guard, id })
            .await
            .map_err(host_error)?;
        json(Application::from(view))
    }

    async fn create(&self, args: CreateApplicationArgs) -> Result<Value, HostError> {
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml).map_err(HostError::new)?,
        };
        let guard = self.write().await?;
        let created = self
            .applications
            .process(CreateApplication {
                guard,
                client_type: args.client_type.map(Into::into),
                spec,
            })
            .await
            .map_err(host_error)?;
        json(CreatedApplication {
            application: created.application.into(),
            client_secret: created.client_secret,
        })
    }

    async fn update(&self, args: UpdateApplicationArgs) -> Result<Value, HostError> {
        let id = application_id(&args.id)?;
        let spec = ApplicationSpec {
            name: args.name,
            icon_url: args.icon_url,
            launch_url: args.launch_url,
            protocol: protocol(args.oidc, args.proxy, args.saml).map_err(HostError::new)?,
        };
        let guard = self.write().await?;
        let view = self
            .applications
            .process(UpdateApplication { guard, id, spec })
            .await
            .map_err(host_error)?;
        json(Application::from(view))
    }

    async fn remove(&self, args: ApplicationIdArgs) -> Result<Value, HostError> {
        let id = application_id(&args.id)?;
        let guard = self.write().await?;
        self.applications
            .process(DeleteApplication { guard, id })
            .await
            .map_err(host_error)?;
        json(Deleted { deleted: true })
    }
}

impl HostObject for Applications {
    fn name(&self) -> &'static str {
        "applications"
    }

    fn description(&self) -> &'static str {
        "The applications that sign in through Veritas (OIDC, forward-auth proxy or SAML)."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method(
                "list",
                "Every application, oldest first, with its protocol settings. Client secrets are \
                 not listed.",
            ),
            method_with::<ApplicationIdArgs>("get", "One application with its protocol settings."),
            method_with::<CreateApplicationArgs>(
                "create",
                "Register an application with the settings of exactly one protocol. A \
                 confidential OIDC client's first client secret is shown only in the result.",
            ),
            method_with::<UpdateApplicationArgs>(
                "update",
                "Replace an application's name, URLs and protocol settings; read it first and \
                 send back what should stay.",
            ),
            method_with::<ApplicationIdArgs>(
                "remove",
                "Delete an application. This cannot be undone.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(async move {
            match method {
                "list" => self.list().await,
                "get" => self.get(arg(&args)?).await,
                "create" => self.create(arg(&args)?).await,
                "update" => self.update(arg(&args)?).await,
                "remove" => self.remove(arg(&args)?).await,
                _ => Err(no_such_method()),
            }
        })
    }
}
