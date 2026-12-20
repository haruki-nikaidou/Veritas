//! The `api` gRPC services: any authenticated caller, each call guarded by
//! the permission proof (`ai_agent.use`, the search backend
//! `ai_agent.manage`).

mod file;
mod memory;
mod search;
mod session;
mod skill;
mod turn;

pub use file::FileRpc;
pub use memory::MemoryRpc;
pub use search::SearchRpc;
pub use session::SessionRpc;
pub use skill::SkillRpc;
pub use turn::TurnRpc;

use crate::entities::db::session::SessionId;
use crate::services::{UseGuard, UseRule};
use base::rpc::convert::uuid;
use base::rpc::guard;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Status};

/// The guard of `request`'s caller, who must hold `ai_agent.use`.
async fn use_guard<T>(
    resolver: &PermissionResolver,
    request: &Request<T>,
) -> Result<UseGuard, Status> {
    let caller = base::rpc::caller(request)?;
    Ok(guard::<_, UseRule>(resolver, caller, Organization).await?)
}

/// A session ID from the wire.
fn session_id(text: &str) -> Result<SessionId, Status> {
    Ok(SessionId(uuid(text)?))
}
