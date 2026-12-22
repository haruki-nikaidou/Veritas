//! # `ai_toolset`: what a module offers AI
//!
//! A module exposes its operations to AI the way it exposes them to gRPC
//! clients: as thin adapters over its services, in its `ai` directory. This
//! crate is the contract between those adapters and the transports that
//! carry them to a model:
//!
//! - a [`Toolbox`] is one named group of operations (`torrents`), each an
//!   [`Operation`]; [`toolset`] turns it into the [`Toolset`] the
//!   transports run;
//! - `mcp` serves every operation as the MCP tool
//!   `<toolset>_<operation>` (`torrents_add`);
//! - `ai_agent` gives agents' scripts each toolset as a global object
//!   (`torrents.add({…})`).
//!
//! `app-server` collects the toolsets into one [`Toolsets`] and hands it to
//! both. A module never names a transport, and a transport never names a
//! module.
//!
//! ## No operation runs unchecked
//!
//! An operation declares its [`Rule`](Operation::Rule), a
//! `wakuwaku::proof::Predicate` like a guarded service's, and the
//! [`Scope`] of the object the rule is about. Its
//! [`run`](Operation::run) takes `Proven<Action<O>, Rule>`, never a bare
//! [`Caller`](rebac::Caller), and the one [`Toolset`] there is (sealed: a
//! module cannot write another) runs a call in this order:
//!
//! 1. decode the argument;
//! 2. prove the rule for the caller on the object the scope locates;
//! 3. ask the transport's [`Approver`], which [`Toolset::call`] requires;
//! 4. run the operation with the proof.
//!
//! ## The permission gate
//!
//! [`Toolset::permitted`] names the operations a caller may use now. A
//! transport shows a model only those, so the model's context holds no
//! operation it would be refused. Each operation is shown when its scope
//! says its rule holds, so the gate and the call ask the same rule. The
//! gate hides; the proof before the call is what protects.
//!
//! ```ignore
//! impl Toolbox for Torrents {
//!     const NAMESPACE: &'static str = "torrents";
//!     const DESCRIPTION: &'static str = "The torrents of the torrent manager.";
//!     type Ctx = PermissionResolver;
//!
//!     fn ctx(&self) -> &PermissionResolver {
//!         &self.resolver
//!     }
//!
//!     fn operations() -> Operations<Self> {
//!         Operations::new().with::<List>()
//!     }
//! }
//!
//! struct List;
//!
//! impl Operation<Torrents> for List {
//!     const NAME: &'static str = "list";
//!     const DESCRIPTION: &'static str = "Every torrent, newest first.";
//!     const EFFECT: Effect = Effect::Read;
//!     type Args = NoArgs;
//!     type Output = TorrentsDto;
//!     type Scope = OnOrganization;
//!     type Rule = Base;
//!
//!     async fn run(torrents: &Torrents, guard: BaseGuard, _: NoArgs) -> Result<TorrentsDto, ToolError> {
//!         let list = torrents.torrents.process(ListTorrents { guard }).await?;
//!         Ok(TorrentsDto::from(list))
//!     }
//! }
//! ```

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

mod approval;
mod operation;
mod spec;
mod toolset;
mod vfd;

pub use approval::{Approver, OpCall};
pub use operation::{
    Locate, NoArgs, ObjectOf, OnOrganization, Operation, Operations, Proof, Scope, Toolbox, holds,
    toolset,
};
pub use spec::{Effect, OpSpec, Schema, TypeSpec};
pub use toolset::{ToolError, ToolFuture, Toolset, Toolsets};
pub use vfd::{ReadVfd, VFD_KEY, VFD_KEYWORD, WriteVfd};
