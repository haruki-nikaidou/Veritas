//! The JavaScript objects agent scripts call Veritas through.
//!
//! Each object is an adapter like a gRPC handler, run as the caller who
//! started the run: decode the arguments, prove the caller's permission,
//! call the service, encode the result. A script can therefore do what its
//! member could do through the API, and nothing more. A failure is an
//! error the script can catch, never the reason behind an internal one.

mod applications;
mod directory;
mod dto;
mod permissions;
mod torrents;

use crate::services::tools::HostFactory;
use automation_script::{HostError, HostObject, MethodSpec};
use connection::services::application::ApplicationService;
use membership::services::group::GroupService;
use membership::services::member::MemberService;
use membership::services::resolver::PermissionResolver;
use membership::services::role::RoleService;
use rebac::Caller;
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;
use torrent::services::source::SourceService;
use torrent::services::torrent::TorrentService;

/// Builds the objects for each caller.
#[derive(Clone)]
pub struct VeritasHosts {
    members: MemberService,
    groups: GroupService,
    roles: RoleService,
    applications: ApplicationService,
    torrents: TorrentService,
    sources: SourceService,
    resolver: PermissionResolver,
}

impl VeritasHosts {
    pub const fn new(
        members: MemberService,
        groups: GroupService,
        roles: RoleService,
        applications: ApplicationService,
        torrents: TorrentService,
        sources: SourceService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            members,
            groups,
            roles,
            applications,
            torrents,
            sources,
            resolver,
        }
    }
}

impl HostFactory for VeritasHosts {
    fn hosts(&self, caller: &Caller) -> Vec<Arc<dyn HostObject>> {
        vec![
            Arc::new(directory::Directory {
                members: self.members.clone(),
                groups: self.groups.clone(),
                resolver: self.resolver.clone(),
                caller: caller.clone(),
            }),
            Arc::new(permissions::Permissions {
                roles: self.roles.clone(),
                resolver: self.resolver.clone(),
                caller: caller.clone(),
            }),
            Arc::new(applications::Applications {
                applications: self.applications.clone(),
                resolver: self.resolver.clone(),
                caller: caller.clone(),
            }),
            Arc::new(torrents::Torrents {
                torrents: self.torrents.clone(),
                sources: self.sources.clone(),
                resolver: self.resolver.clone(),
                caller: caller.clone(),
            }),
        ]
    }
}

/// What a script is told about `error`.
fn host_error(error: base::Error) -> HostError {
    HostError::new(match error {
        base::Error::PermissionsDenied => "permission denied",
        base::Error::InvalidInput => "invalid input",
        base::Error::NotFound => "not found",
        base::Error::StepUpRequired => "this needs a recent sign-in",
        error => {
            tracing::error!(%error, "a script's call failed");
            "internal error"
        }
    })
}

/// What a script is told about a torrent manager's `error`: its own words,
/// but for an internal one.
fn torrent_error(error: torrent::error::Error) -> HostError {
    match error {
        torrent::error::Error::Internal(error) => host_error(error),
        error => HostError::new(error.to_string()),
    }
}

/// The first argument, as `T`.
fn arg<T: DeserializeOwned>(args: &[Value]) -> Result<T, HostError> {
    let first = args.first().cloned().unwrap_or(Value::Null);
    serde_json::from_value(first).map_err(|_| HostError::new("invalid arguments"))
}

/// `value` as JSON.
fn json(value: impl Serialize) -> Result<Value, HostError> {
    serde_json::to_value(value).map_err(|error| {
        tracing::error!(%error, "a script's result did not serialize");
        HostError::new("internal error")
    })
}

/// The method's answer when there is no such method.
fn no_such_method() -> HostError {
    HostError::new("no such method")
}

/// A method without an argument.
const fn method(name: &'static str, description: &'static str) -> MethodSpec {
    MethodSpec {
        name,
        description,
        params: None,
    }
}

/// A method taking one argument of type `T`.
fn method_with<T: JsonSchema>(name: &'static str, description: &'static str) -> MethodSpec {
    MethodSpec {
        name,
        description,
        params: Some(schemars::schema_for!(T).to_value()),
    }
}
