//! `InstitutionService`: where members hold accounts. An institution
//! groups its owner's accounts and has no balance of its own.

use crate::entities::db::institution::{
    DeleteInstitution as DeleteRow, FindInstitution, InsertInstitution, InstitutionEntity,
    InstitutionId, ListInstitutions as ListRows, RenameInstitution,
};
use crate::error::{Error, name_taken};
use crate::services::{OwnerNames, Reach, owner_of, within};
use crate::utils::text;
use kanau::processor::Processor;
use membership::services::query::MembershipQueryService;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Lists and changes institutions.
#[derive(Clone)]
pub struct InstitutionService {
    db: Db<PgSource, ReadWrite>,
    directory: MembershipQueryService,
}

/// An institution as the caller sees it.
#[derive(Debug, Clone)]
pub struct InstitutionView {
    pub row: InstitutionEntity,
    pub owner_name: String,
}

impl InstitutionService {
    pub const fn new(db: Db<PgSource, ReadWrite>, directory: MembershipQueryService) -> Self {
        Self { db, directory }
    }

    async fn views(&self, rows: Vec<InstitutionEntity>) -> Result<Vec<InstitutionView>, Error> {
        let mut names = OwnerNames::new(&self.directory);
        let mut views = Vec::with_capacity(rows.len());
        for row in rows {
            views.push(InstitutionView {
                owner_name: names.name(row.owner_id).await?,
                row,
            });
        }
        Ok(views)
    }

    async fn view(&self, row: InstitutionEntity) -> Result<InstitutionView, Error> {
        self.views(vec![row])
            .await?
            .pop()
            .ok_or_else(|| base::Error::NotFound.into())
    }

    /// `NotFound` unless institution `id` is within `reach`.
    async fn check(&self, reach: &Reach, id: InstitutionId) -> Result<(), Error> {
        let row = self
            .db
            .process(FindInstitution { id })
            .await?
            .ok_or(base::Error::NotFound)?;
        within(reach, row.owner_id)
    }
}

/// Institutions within reach: the caller's, or everyone's; by owner, then
/// name.
pub struct ListInstitutions {
    pub reach: Reach,
}

impl Processor<ListInstitutions> for InstitutionService {
    type Output = Vec<InstitutionView>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListInstitutions", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: ListInstitutions) -> Result<Vec<InstitutionView>, Error> {
        let rows = self
            .db
            .process(ListRows {
                owner: input.reach.viewer(),
            })
            .await?;
        self.views(rows).await
    }
}

/// Add an institution for the caller, or with `owner` (a username) for that
/// member, which needs everyone's books within reach (`PermissionsDenied`
/// otherwise; `NotFound` when no active member has the name).
/// [`Error::NameTaken`] when the owner has one of the name.
pub struct CreateInstitution {
    pub reach: Reach,
    pub owner: Option<String>,
    pub name: String,
}

impl Processor<CreateInstitution> for InstitutionService {
    type Output = InstitutionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:CreateInstitution", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: CreateInstitution) -> Result<InstitutionView, Error> {
        let name = text::bounded(&input.name, 1, 64)?;
        let owner_id = owner_of(&input.reach, &self.directory, input.owner).await?;
        let row = self
            .db
            .process(InsertInstitution {
                id: InstitutionId::generate(),
                owner_id,
                name,
            })
            .await
            .map_err(name_taken)?;
        self.view(row).await
    }
}

/// Rename an institution within reach. `NotFound` out of reach;
/// [`Error::NameTaken`] as for [`CreateInstitution`].
pub struct UpdateInstitution {
    pub reach: Reach,
    pub id: InstitutionId,
    pub name: String,
}

impl Processor<UpdateInstitution> for InstitutionService {
    type Output = InstitutionView;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateInstitution", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: UpdateInstitution) -> Result<InstitutionView, Error> {
        let name = text::bounded(&input.name, 1, 64)?;
        self.check(&input.reach, input.id).await?;
        let row = self
            .db
            .process(RenameInstitution { id: input.id, name })
            .await
            .map_err(name_taken)?
            .ok_or(base::Error::NotFound)?;
        self.view(row).await
    }
}

/// Delete an institution within reach; its accounts stay, at no
/// institution. `NotFound` out of reach; [`Error::NameTaken`] when one of
/// its accounts has the name of an account of the owner that is at none
/// already, and then nothing changes.
pub struct DeleteInstitution {
    pub reach: Reach,
    pub id: InstitutionId,
}

impl Processor<DeleteInstitution> for InstitutionService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteInstitution", skip_all, err, fields(identity = %input.reach.caller().subject()))]
    async fn process(&self, input: DeleteInstitution) -> Result<(), Error> {
        self.check(&input.reach, input.id).await?;
        let deleted = self
            .db
            .process(DeleteRow { id: input.id })
            .await
            .map_err(name_taken)?;
        if deleted {
            Ok(())
        } else {
            Err(base::Error::NotFound.into())
        }
    }
}
