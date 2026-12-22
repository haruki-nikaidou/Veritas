//! The `bookkeeping.institution` table: where members hold accounts.

use super::account::AccountEntity;
use membership::entities::db::member::MemberId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(transparent)]
pub struct InstitutionId(pub Uuid);

impl InstitutionId {
    /// A fresh, time-ordered ID.
    pub fn generate() -> Self {
        Self(Uuid::now_v7())
    }
}

/// A row of `bookkeeping.institution`: a bank, a broker, an exchange.
/// `owner_id` never changes. `name` is trimmed, 1 to 64 characters, unique
/// among the owner's institutions whatever its case.
#[derive(Debug, Clone)]
pub struct InstitutionEntity {
    pub id: InstitutionId,
    pub owner_id: MemberId,
    pub name: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for InstitutionEntity {}

/// Institutions by owner, then name: `owner`'s, or every one.
#[derive(Debug, Clone, Copy)]
pub struct ListInstitutions {
    pub owner: Option<MemberId>,
}

impl Query for ListInstitutions {
    type Effect = Read<InstitutionEntity>;
}

impl Execute<PgSource> for ListInstitutions {
    type Output = Vec<InstitutionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListInstitutions", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_file_as!(
            InstitutionEntity,
            "sql/list_institutions.sql",
            self.owner as Option<MemberId>,
        )
        .fetch_all(conn)
        .await
    }
}

/// The institution `id`, if any.
#[derive(Debug, Clone, Copy)]
pub struct FindInstitution {
    pub id: InstitutionId,
}

impl Query for FindInstitution {
    type Effect = Read<InstitutionEntity>;
}

impl Execute<PgSource> for FindInstitution {
    type Output = Option<InstitutionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:FindInstitution", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            InstitutionEntity,
            r#"
            SELECT "id" AS "id: InstitutionId", "owner_id" AS "owner_id: MemberId", "name", "created_at"
            FROM "bookkeeping"."institution" WHERE "id" = $1
            "#,
            self.id as InstitutionId,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Store an institution. A name the owner has is a unique violation.
#[derive(Debug, Clone)]
pub struct InsertInstitution {
    pub id: InstitutionId,
    pub owner_id: MemberId,
    pub name: String,
}

impl Query for InsertInstitution {
    type Effect = Write<InstitutionEntity>;
}

impl Execute<PgSource> for InsertInstitution {
    type Output = InstitutionEntity;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertInstitution", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            InstitutionEntity,
            r#"
            INSERT INTO "bookkeeping"."institution" ("id", "owner_id", "name") VALUES ($1, $2, $3)
            RETURNING "id" AS "id: InstitutionId", "owner_id" AS "owner_id: MemberId", "name", "created_at"
            "#,
            self.id as InstitutionId,
            self.owner_id as MemberId,
            self.name,
        )
        .fetch_one(conn)
        .await
    }
}

/// Rename an institution; `None` when there is none. A name the owner has
/// is a unique violation.
#[derive(Debug, Clone)]
pub struct RenameInstitution {
    pub id: InstitutionId,
    pub name: String,
}

impl Query for RenameInstitution {
    type Effect = Write<InstitutionEntity>;
}

impl Execute<PgSource> for RenameInstitution {
    type Output = Option<InstitutionEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:RenameInstitution", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            InstitutionEntity,
            r#"
            UPDATE "bookkeeping"."institution" SET "name" = $2 WHERE "id" = $1
            RETURNING "id" AS "id: InstitutionId", "owner_id" AS "owner_id: MemberId", "name", "created_at"
            "#,
            self.id as InstitutionId,
            self.name,
        )
        .fetch_optional(conn)
        .await
    }
}

/// Delete an institution, leaving its accounts at none, in one statement.
/// Outputs whether there was one. An account of it named like one of the
/// owner's accounts at no institution is a unique violation, and nothing
/// changes.
#[derive(Debug, Clone, Copy)]
pub struct DeleteInstitution {
    pub id: InstitutionId,
}

impl Query for DeleteInstitution {
    type Effect = (Write<InstitutionEntity>, Write<AccountEntity>);
}

impl Execute<PgSource> for DeleteInstitution {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:DeleteInstitution", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let deleted = sqlx::query_file!("sql/delete_institution.sql", self.id as InstitutionId)
            .execute(conn)
            .await?;
        Ok(deleted.rows_affected() > 0)
    }
}
