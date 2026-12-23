//! The family's accounts at the private sites, and the sessions they open.
//!
//! A secret is write-only: it is encrypted here with the key of the
//! deployment's secrets at rest (`MAILER_SECRET_KEY`), bound to its site,
//! and no output carries it back.

use super::{Site, SiteKind};
use crate::entities::db::site_account::{
    DeleteSiteAccount, FindSiteAccount, ListSiteAccounts, SiteAccountEntity, SiteSecret,
    UpsertSiteAccount,
};
use crate::error::{Error, SiteError, SiteFailure};
use crate::services::{BaseGuard, ManageGuard};
use anyhow::anyhow;
use kanau::processor::Processor;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::PrimitiveDateTime;
use type_safe_data::encryption::Key256;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

const MAX_SECRET_BYTES: usize = 4096;

/// A session in memory. It stays when its account is removed or its secret
/// replaced: the next session waits in its queue.
struct Session {
    /// `updated_at` of the account it signed in with; `None` while its secret
    /// is only being tried.
    stamp: Option<PrimitiveDateTime>,
    site: Site,
}

/// Lists, sets and removes the accounts, and signs in with them.
///
/// The sessions are in the memory of this process: sites are asked by the
/// `grpc` worker alone, which runs as one process.
#[derive(Clone)]
pub struct SiteAccountService {
    db: Db<PgSource, ReadWrite>,
    secret_key: Option<Arc<Key256>>,
    sessions: Arc<Mutex<HashMap<SiteKind, Session>>>,
}

impl SiteAccountService {
    /// `secret_key` is `MAILER_SECRET_KEY`; `None` while it is unset, which
    /// refuses to store an account.
    pub fn new(db: Db<PgSource, ReadWrite>, secret_key: Option<Arc<Key256>>) -> Self {
        Self {
            db,
            secret_key,
            sessions: Arc::default(),
        }
    }

    fn key(&self) -> Result<&Key256, Error> {
        self.secret_key.as_deref().ok_or_else(|| {
            base::Error::BusinessPanic(anyhow!(
                "MAILER_SECRET_KEY is unset; it is needed to store site cookies"
            ))
            .into()
        })
    }

    fn sessions(&self) -> MutexGuard<'_, HashMap<SiteKind, Session>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The session of the account at `kind`; unguarded, each operation
    /// calling it is guarded. [`SiteFailure::NotConfigured`] without an
    /// account.
    pub(super) async fn session(&self, kind: SiteKind) -> Result<Site, Error> {
        let account = self
            .db
            .process(FindSiteAccount { site: kind })
            .await?
            .ok_or(SiteError {
                site: kind,
                failure: SiteFailure::NotConfigured,
            })?;
        let mut sessions = self.sessions();
        let known = sessions.get(&kind);
        if let Some(known) = known.filter(|known| known.stamp == Some(account.updated_at)) {
            return Ok(known.site.clone());
        }
        let site = self.sign_in(&account, known.map(|known| &known.site))?;
        sessions.insert(
            kind,
            Session {
                stamp: Some(account.updated_at),
                site: site.clone(),
            },
        );
        Ok(site)
    }

    /// A secret that does not decrypt was stored under another key: a
    /// configuration error.
    fn sign_in(&self, account: &SiteAccountEntity, queue_of: Option<&Site>) -> Result<Site, Error> {
        let secret = account
            .secret_encrypted
            .decrypt(self.key()?, &account.site.secret_associated_data())
            .map_err(|error| {
                base::Error::BusinessPanic(anyhow!(
                    "the secret of site {} does not decrypt: {error}",
                    account.site
                ))
            })?;
        Site::sign_in(account.site, &secret, queue_of)
    }

    /// A session to try `secret` with. The first one at a site is kept for
    /// its queue, so that the next try waits its turn.
    fn candidate(&self, kind: SiteKind, secret: &str) -> Result<Site, Error> {
        let mut sessions = self.sessions();
        let known = sessions.get(&kind).map(|known| &known.site);
        let site = Site::sign_in(kind, secret, known)?;
        sessions.entry(kind).or_insert_with(|| Session {
            stamp: None,
            site: site.clone(),
        });
        Ok(site)
    }
}

/// Every site Veritas knows, and whether an account is set there.
pub struct ListSites {
    pub guard: BaseGuard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteStatus {
    pub kind: SiteKind,
    /// When its secret was last set, in UTC; `None` without an account.
    pub updated_at: Option<PrimitiveDateTime>,
}

impl Processor<ListSites> for SiteAccountService {
    type Output = Vec<SiteStatus>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSites", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListSites) -> Result<Vec<SiteStatus>, Error> {
        let accounts = self.db.process(ListSiteAccounts).await?;
        let status = |kind: SiteKind| SiteStatus {
            kind,
            updated_at: accounts
                .iter()
                .find(|account| account.site == kind)
                .map(|account| account.updated_at),
        };
        Ok(SiteKind::ALL.iter().copied().map(status).collect())
    }
}

/// Set what signs in at a site, once the site took it. `InvalidInput` for a
/// secret that is empty, over 4096 bytes or that the site cannot take.
pub struct SetSiteAccount {
    pub guard: ManageGuard,
    pub site: SiteKind,
    pub secret: String,
}

impl Processor<SetSiteAccount> for SiteAccountService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:SetSiteAccount", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetSiteAccount) -> Result<(), Error> {
        let secret = input.secret.trim();
        if secret.is_empty() || secret.len() > MAX_SECRET_BYTES {
            return Err(base::Error::InvalidInput.into());
        }
        let key = self.key()?;
        let site = self.candidate(input.site, secret)?;
        site.traffic().await?;
        let secret = SiteSecret::encrypt(key, secret, &input.site.secret_associated_data())
            .map_err(|error| base::Error::Io(error.into()))?;
        let account = self
            .db
            .process(UpsertSiteAccount {
                site: input.site,
                secret,
            })
            .await?;
        self.sessions().insert(
            input.site,
            Session {
                stamp: Some(account.updated_at),
                site,
            },
        );
        Ok(())
    }
}

/// Forget what signs in at a site. `NotFound` without an account.
pub struct RemoveSiteAccount {
    pub guard: ManageGuard,
    pub site: SiteKind,
}

impl Processor<RemoveSiteAccount> for SiteAccountService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:RemoveSiteAccount", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: RemoveSiteAccount) -> Result<(), Error> {
        let removed = self
            .db
            .process(DeleteSiteAccount { site: input.site })
            .await?;
        if !removed {
            return Err(base::Error::NotFound.into());
        }
        Ok(())
    }
}
