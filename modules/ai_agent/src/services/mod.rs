//! The services, and the rules their operations are guarded by.

pub mod gateway;
pub mod memory;
pub mod provider;
pub mod run;
pub mod seed;
pub mod settings;
pub mod skill;
pub mod spend;
pub mod tools;

use crate::entities::db::provider::ProviderEntity;
use crate::error::Error;
use crate::permissions::{ControlSpend, ManageAi, UseAi};
use anyhow::anyhow;
use membership::services::access::{Allowed, Guard, MemberObject, SelfOr};
use membership::services::resolver::PermissionResolver;
use rebac::{IsSelf, Organization};
use std::time::SystemTime;
use time::{OffsetDateTime, PrimitiveDateTime};
use type_safe_data::encryption::Key256;

/// The caller holds `ai_agent.use`.
pub type UseRule = Allowed<UseAi, Organization>;
pub type UseGuard = Guard<Organization, UseRule>;
/// The caller holds `ai_agent.manage`.
pub type ManageRule = Allowed<ManageAi, Organization>;
pub type ManageGuard = Guard<Organization, ManageRule>;
/// The caller holds `ai_agent.spend_control`.
pub type SpendRule = Allowed<ControlSpend, Organization>;
pub type SpendGuard = Guard<Organization, SpendRule>;
/// The member is the caller, or the caller holds `ai_agent.spend_control`.
pub type OwnUsageRule = SelfOr<ControlSpend, MemberObject>;
pub type OwnUsageGuard = Guard<MemberObject, OwnUsageRule>;
/// The member is the caller.
pub type OwnRunGuard = Guard<MemberObject, IsSelf<PermissionResolver>>;

/// Now.
fn now() -> OffsetDateTime {
    SystemTime::now().into()
}

/// Now, in UTC, as the tables store it.
fn now_utc() -> PrimitiveDateTime {
    crate::utils::period::utc(now())
}

/// The key of `provider`, decrypted with `key`; a missing key or a
/// ciphertext under another key is a configuration error.
fn provider_api_key(key: Option<&Key256>, provider: &ProviderEntity) -> Result<String, Error> {
    let key = key.ok_or_else(|| {
        base::Error::BusinessPanic(anyhow!(
            "MAILER_SECRET_KEY is unset; it is needed to decrypt AI provider API keys"
        ))
    })?;
    let plain = provider
        .api_key_encrypted
        .decrypt(key, &provider.id.api_key_associated_data())
        .map_err(|error| {
            base::Error::BusinessPanic(anyhow!(
                "the API key of AI provider {} does not decrypt: {error}",
                provider.id.0
            ))
        })?;
    Ok(plain.as_str().to_owned())
}
