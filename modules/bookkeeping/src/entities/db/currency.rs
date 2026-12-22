//! The `bookkeeping.currency` table: the currencies accounts are held in,
//! and their rates to the base currency.

use rust_decimal::Decimal;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// An ISO 4217 code: three uppercase letters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct CurrencyCode(pub String);

/// A row of `bookkeeping.currency`. At most one row is the base, and the
/// base's `rate` is 1; once any currency exists, one is the base.
#[derive(Debug, Clone)]
pub struct CurrencyEntity {
    pub code: CurrencyCode,
    /// Decimal places of the minor unit amounts are stored in, 0 to 4.
    pub exponent: i16,
    /// What one unit is worth in base-currency units; positive.
    pub rate: Decimal,
    pub is_base: bool,
    /// UTC. When the rate last changed.
    pub updated_at: PrimitiveDateTime,
}

impl Entity for CurrencyEntity {}

/// Every currency, the base first, then by code.
#[derive(Debug, Clone, Copy)]
pub struct ListCurrencies;

impl Query for ListCurrencies {
    type Effect = Read<CurrencyEntity>;
}

impl Execute<PgSource> for ListCurrencies {
    type Output = Vec<CurrencyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListCurrencies", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CurrencyEntity,
            r#"
            SELECT "code" AS "code: CurrencyCode", "exponent", "rate", "is_base", "updated_at"
            FROM "bookkeeping"."currency" ORDER BY "is_base" DESC, "code"
            "#,
        )
        .fetch_all(conn)
        .await
    }
}

/// The currency `code`, if any.
#[derive(Debug, Clone)]
pub struct FindCurrency {
    pub code: CurrencyCode,
}

impl Query for FindCurrency {
    type Effect = Read<CurrencyEntity>;
}

impl Execute<PgSource> for FindCurrency {
    type Output = Option<CurrencyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindCurrency", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CurrencyEntity,
            r#"
            SELECT "code" AS "code: CurrencyCode", "exponent", "rate", "is_base", "updated_at"
            FROM "bookkeeping"."currency" WHERE "code" = $1
            "#,
            self.code as CurrencyCode,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Lock the currency `code` for the rest of the transaction; `None` if there
/// is none.
#[derive(Debug, Clone)]
pub struct LockCurrency {
    pub code: CurrencyCode,
}

impl Query for LockCurrency {
    type Effect = Write<CurrencyEntity>;
}

impl Execute<PgSource> for LockCurrency {
    type Output = Option<CurrencyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:LockCurrency", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CurrencyEntity,
            r#"
            SELECT "code" AS "code: CurrencyCode", "exponent", "rate", "is_base", "updated_at"
            FROM "bookkeeping"."currency" WHERE "code" = $1
            FOR UPDATE
            "#,
            self.code as CurrencyCode,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Store a currency. The first one becomes the base at rate 1, whatever
/// `rate` says. A taken code is a unique violation.
#[derive(Debug, Clone)]
pub struct InsertCurrency {
    pub code: CurrencyCode,
    pub exponent: i16,
    pub rate: Decimal,
}

impl Query for InsertCurrency {
    type Effect = (Read<CurrencyEntity>, Write<CurrencyEntity>);
}

impl Execute<PgSource> for InsertCurrency {
    type Output = CurrencyEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertCurrency", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            CurrencyEntity,
            "sql/insert_currency.sql",
            self.code as CurrencyCode,
            self.exponent,
            self.rate,
        )
        .fetch_one(conn)
        .await
    }
}

/// Set the rate of `code`, which is not the base; `None` when there is no
/// such currency or it is the base.
#[derive(Debug, Clone)]
pub struct UpdateCurrencyRate {
    pub code: CurrencyCode,
    pub rate: Decimal,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for UpdateCurrencyRate {
    type Effect = Write<CurrencyEntity>;
}

impl Execute<PgSource> for UpdateCurrencyRate {
    type Output = Option<CurrencyEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:UpdateCurrencyRate", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            CurrencyEntity,
            r#"
            UPDATE "bookkeeping"."currency" SET "rate" = $2, "updated_at" = $3
            WHERE "code" = $1 AND NOT "is_base"
            RETURNING "code" AS "code: CurrencyCode", "exponent", "rate", "is_base", "updated_at"
            "#,
            self.code as CurrencyCode,
            self.rate,
            self.at,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Make no currency the base, for [`RebaseCurrencies`] in the same
/// transaction.
#[derive(Debug, Clone, Copy)]
pub struct ClearBaseCurrency;

impl Query for ClearBaseCurrency {
    type Effect = Write<CurrencyEntity>;
}

impl Execute<PgSource> for ClearBaseCurrency {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ClearBaseCurrency", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(r#"UPDATE "bookkeeping"."currency" SET "is_base" = false WHERE "is_base""#)
            .execute(conn)
            .await?;
        Ok(())
    }
}

/// Make `code` the base: divide every rate by `rate`, `code`'s own, so it
/// becomes 1. Runs after [`ClearBaseCurrency`].
#[derive(Debug, Clone)]
pub struct RebaseCurrencies {
    pub code: CurrencyCode,
    pub rate: Decimal,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for RebaseCurrencies {
    type Effect = Write<CurrencyEntity>;
}

impl Execute<PgSource> for RebaseCurrencies {
    type Output = ();
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RebaseCurrencies", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query!(
            r#"
            UPDATE "bookkeeping"."currency"
            SET "rate" = "rate" / $2, "is_base" = ("code" = $1), "updated_at" = $3
            "#,
            self.code as CurrencyCode,
            self.rate,
            self.at,
        )
        .execute(conn)
        .await?;
        Ok(())
    }
}

/// Delete the currency `code`. Outputs whether there was one; an account
/// held in it is a foreign-key violation.
#[derive(Debug, Clone)]
pub struct DeleteCurrency {
    pub code: CurrencyCode,
}

impl Query for DeleteCurrency {
    type Effect = Write<CurrencyEntity>;
}

impl Execute<PgSource> for DeleteCurrency {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteCurrency", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query!(
            r#"DELETE FROM "bookkeeping"."currency" WHERE "code" = $1"#,
            self.code as CurrencyCode,
        )
        .execute(conn)
        .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
