//! The `torrent.site_account` table: what signs Veritas in at each private
//! site. At most one account per site.
//!
//! A secret is stored encrypted and bound to its site (see
//! [`SiteKind::secret_associated_data`]), so a ciphertext copied into
//! another row fails to decrypt.

use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use std::fmt;
use time::PrimitiveDateTime;
use type_safe_data::encryption::{DefaultSymmetricEncryption, EncryptedString};
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// An encrypted cookie, or whatever else signs in at a site.
pub type SiteSecret = EncryptedString<DefaultSymmetricEncryption>;

/// A private site Veritas knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SiteKind {
    /// <https://u2.dmhy.org>, a tracker that also has subtitles.
    U2,
}

impl SiteKind {
    pub const ALL: &'static [Self] = &[Self::U2];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::U2 => "u2",
        }
    }

    /// What members call it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::U2 => "U2",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|site| site.as_str() == text)
    }

    pub const fn offers_subtitles(self) -> bool {
        match self {
            Self::U2 => true,
        }
    }

    /// Associated data of this site's encrypted secret.
    pub fn secret_associated_data(self) -> Vec<u8> {
        [
            b"torrent.site_account.secret:".as_slice(),
            self.as_str().as_bytes(),
        ]
        .concat()
    }
}

impl fmt::Display for SiteKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Type<Postgres> for SiteKind {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for SiteKind {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for SiteKind {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        let text = <&str as Decode<Postgres>>::decode(value)?;
        Self::parse(text).ok_or_else(|| format!("unknown site {text:?}").into())
    }
}

/// A row of `torrent.site_account`.
#[derive(Debug, Clone)]
pub struct SiteAccountEntity {
    pub site: SiteKind,
    pub secret_encrypted: SiteSecret,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// When the secret was last set. UTC.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for SiteAccountEntity {}

/// Every account, ordered by site.
#[derive(Debug, Clone, Copy)]
pub struct ListSiteAccounts;

impl Query for ListSiteAccounts {
    type Effect = Read<SiteAccountEntity>;
}

impl Execute<PgSource> for ListSiteAccounts {
    type Output = Vec<SiteAccountEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListSiteAccounts", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SiteAccountEntity,
            r#"SELECT "site" AS "site: SiteKind", "secret_encrypted" AS "secret_encrypted: SiteSecret",
                   "created_at", "updated_at"
               FROM "torrent"."site_account" ORDER BY "site""#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The account at `site`, if one is set.
#[derive(Debug, Clone, Copy)]
pub struct FindSiteAccount {
    pub site: SiteKind,
}

impl Query for FindSiteAccount {
    type Effect = Read<SiteAccountEntity>;
}

impl Execute<PgSource> for FindSiteAccount {
    type Output = Option<SiteAccountEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindSiteAccount", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SiteAccountEntity,
            r#"SELECT "site" AS "site: SiteKind", "secret_encrypted" AS "secret_encrypted: SiteSecret",
                   "created_at", "updated_at"
               FROM "torrent"."site_account" WHERE "site" = $1"#,
            self.site as SiteKind,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Set the account at `site`, replacing its secret when it has one.
#[derive(Debug)]
pub struct UpsertSiteAccount {
    pub site: SiteKind,
    pub secret: SiteSecret,
}

impl Query for UpsertSiteAccount {
    type Effect = Write<SiteAccountEntity>;
}

impl Execute<PgSource> for UpsertSiteAccount {
    type Output = SiteAccountEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpsertSiteAccount", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            SiteAccountEntity,
            r#"INSERT INTO "torrent"."site_account" ("site", "secret_encrypted") VALUES ($1, $2)
               ON CONFLICT ("site") DO UPDATE SET "secret_encrypted" = EXCLUDED."secret_encrypted",
                   "updated_at" = (now() AT TIME ZONE 'UTC')
               RETURNING "site" AS "site: SiteKind",
                   "secret_encrypted" AS "secret_encrypted: SiteSecret", "created_at", "updated_at""#,
            self.site as SiteKind,
            self.secret as SiteSecret,
        )
        .fetch_one(conn)
        .await
    }
}

/// Remove the account at `site`; whether one was set.
#[derive(Debug, Clone, Copy)]
pub struct DeleteSiteAccount {
    pub site: SiteKind,
}

impl Query for DeleteSiteAccount {
    type Effect = Write<SiteAccountEntity>;
}

impl Execute<PgSource> for DeleteSiteAccount {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteSiteAccount", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"DELETE FROM "torrent"."site_account" WHERE "site" = $1"#,
            self.site as SiteKind,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() > 0)
    }
}
