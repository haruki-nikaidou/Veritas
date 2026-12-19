//! The services, the rules their operations are guarded by, and
//! [`Reach`]: whose books an operation may see and change.
//!
//! Every member-facing rule includes [`Base`]: `bookkeeping.base` is the
//! door to the whole application.

pub mod account;
pub mod category;
pub mod currency;
pub mod institution;
pub mod investment;
pub mod recurring;
pub mod seed;
pub mod share;
pub mod statistics;
pub mod transaction;

use crate::error::Error;
use crate::permissions::{ControlBookkeeping, UseBookkeeping};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::access::{Allowed, Guard};
use membership::services::query::{FindMemberNames, FindSignInMember, MembershipQueryService};
use membership::services::resolver::PermissionResolver;
use rebac::{Caller, Organization, Subject};
use std::collections::HashMap;
use uuid::Uuid;
use wakuwaku::entity::sqlx::transaction::{TxEnd, TxError, TxFlow, TxOutput};
use wakuwaku::proof::And;

/// The caller holds `bookkeeping.base`.
pub type Base = Allowed<UseBookkeeping, Organization>;
/// [`Base`], and `bookkeeping.spend_control`.
pub type Control = And<Base, Allowed<ControlBookkeeping, Organization>>;

pub type BaseGuard = Guard<Organization, Base>;
pub type ControlGuard = Guard<Organization, Control>;

/// Whose books an operation reaches.
#[derive(Debug)]
pub enum Reach {
    /// The caller's own books, and what others made public.
    Own(BaseGuard),
    /// Everyone's books.
    All(ControlGuard),
}

impl Reach {
    /// Who is calling.
    pub fn caller(&self) -> &Caller {
        match self {
            Self::Own(guard) => &guard.subject().caller,
            Self::All(guard) => &guard.subject().caller,
        }
    }

    /// The caller as a member; `None` for a service account, which owns no
    /// books.
    pub fn member(&self) -> Option<MemberId> {
        match self.caller().subject() {
            Subject::Member(id) => Some(MemberId(id)),
            Subject::ServiceAccount(_) => None,
        }
    }

    /// Whether everyone's books are within reach.
    pub const fn is_all(&self) -> bool {
        matches!(self, Self::All(_))
    }

    /// Whether `owner`'s books are within reach.
    pub fn covers(&self, owner: MemberId) -> bool {
        self.is_all() || self.member() == Some(owner)
    }

    /// The member listings are limited to, with others' public rows;
    /// `None`: no limit. A service account sees only public rows.
    pub fn viewer(&self) -> Option<MemberId> {
        if self.is_all() {
            None
        } else {
            Some(self.member().unwrap_or(MemberId(Uuid::nil())))
        }
    }
}

/// The reach a listing asks for: everyone's books with `all`, which needs
/// `bookkeeping.spend_control`, else the caller's own.
pub async fn reach(
    resolver: &PermissionResolver,
    caller: Caller,
    all: bool,
) -> Result<Reach, base::Error> {
    if all {
        Ok(Reach::All(
            guard::<_, Control>(resolver, caller, Organization).await?,
        ))
    } else {
        Ok(Reach::Own(
            guard::<_, Base>(resolver, caller, Organization).await?,
        ))
    }
}

/// The widest reach the caller has: for operations on one named object.
pub async fn widest_reach(
    resolver: &PermissionResolver,
    caller: Caller,
) -> Result<Reach, base::Error> {
    match guard::<_, Control>(resolver, caller.clone(), Organization).await {
        Ok(guard) => Ok(Reach::All(guard)),
        Err(base::Error::PermissionsDenied) => Ok(Reach::Own(
            guard::<_, Base>(resolver, caller, Organization).await?,
        )),
        Err(error) => Err(error),
    }
}

/// `NotFound` unless `owner`'s books are within `reach`: what is out of
/// reach does not exist for the caller.
pub(crate) fn within(reach: &Reach, owner: MemberId) -> Result<(), Error> {
    if reach.covers(owner) {
        Ok(())
    } else {
        Err(base::Error::NotFound.into())
    }
}

/// The names of the owners of the rows of one answer, each read once: the
/// display name, else the username, else empty.
pub(crate) struct OwnerNames<'a> {
    directory: &'a MembershipQueryService,
    names: HashMap<MemberId, String>,
}

impl<'a> OwnerNames<'a> {
    pub(crate) fn new(directory: &'a MembershipQueryService) -> Self {
        Self {
            directory,
            names: HashMap::new(),
        }
    }

    pub(crate) async fn name(&mut self, member: MemberId) -> Result<String, Error> {
        if let Some(name) = self.names.get(&member) {
            return Ok(name.clone());
        }
        let names = self.directory.process(FindMemberNames { member }).await?;
        let name = names
            .and_then(|names| names.display_name.or(names.username))
            .unwrap_or_default();
        self.names.insert(member, name.clone());
        Ok(name)
    }
}

/// Whose books a new row goes into: the caller's, or with `owner` (a
/// username) that member's, which needs everyone's books within reach
/// (`PermissionsDenied` otherwise; `NotFound` when no active member has the
/// name). `InvalidInput` for a caller who is not a member.
pub(crate) async fn owner_of(
    reach: &Reach,
    directory: &MembershipQueryService,
    owner: Option<String>,
) -> Result<MemberId, Error> {
    match owner {
        None => Ok(reach.member().ok_or(base::Error::InvalidInput)?),
        Some(_) if !reach.is_all() => Err(base::Error::PermissionsDenied.into()),
        Some(identifier) => Ok(directory
            .process(FindSignInMember { identifier })
            .await?
            .ok_or(base::Error::NotFound)?),
    }
}

/// The end of a flow that failed with `error`: roll back.
const fn rollback<F>(error: F::Abort) -> TxEnd<F>
where
    F: TxFlow<Report = ()>,
{
    TxEnd::Rollback {
        output: error,
        report: (),
    }
}

/// The commit output of a flow, or why it didn't commit.
pub(crate) fn committed<C, E>(result: Result<TxOutput<C, E>, TxError>) -> Result<C, E>
where
    E: From<base::Error>,
{
    match result.map_err(base::Error::from)? {
        TxOutput::Committed(output) => Ok(output),
        TxOutput::RolledBack(error) => Err(error),
    }
}

/// Run a query in a flow's `step` on the `mut` transaction `$tx`, and
/// evaluate to its output; on an error, end the flow with a rollback whose
/// output is the error, as the flow's `Abort`.
macro_rules! try_run {
    ($tx:ident, $query:expr) => {{
        let (next, result) = $tx.run($query).await;
        $tx = next;
        match result {
            Ok(value) => value,
            Err(error) => {
                return $tx
                    .end(Self::End($crate::services::rollback(
                        ::core::convert::From::from(error),
                    )))
                    .await;
            }
        }
    }};
}

/// End a flow's `step` with a rollback whose output is `$error`, as the
/// flow's `Abort`.
macro_rules! bail {
    ($tx:ident, $error:expr) => {
        return $tx
            .end(Self::End($crate::services::rollback(
                ::core::convert::From::from($error),
            )))
            .await
    };
}

use {bail, try_run};
