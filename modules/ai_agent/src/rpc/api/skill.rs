//! `app.ai_agent.api.SkillService`.

use crate::entities::db::skill::SkillEntity;
use crate::services::ManageRule;
use crate::services::skill::{CreateSkill, DeleteSkill, ListSkills, SkillService, UpdateSkill};
use app_protobuf::ai_agent::api as pb;
use app_protobuf::ai_agent::api::skill_service_server::SkillService as SkillApi;
use base::rpc::convert::{timestamp, uuid};
use base::rpc::guard;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use rebac::Organization;
use tonic::{Request, Response, Status};

/// The skills over gRPC.
#[derive(Clone)]
pub struct SkillRpc {
    skills: SkillService,
    resolver: PermissionResolver,
}

impl SkillRpc {
    pub const fn new(skills: SkillService, resolver: PermissionResolver) -> Self {
        Self { skills, resolver }
    }
}

fn skill(row: SkillEntity) -> pb::Skill {
    pb::Skill {
        id: row.id.to_string(),
        name: row.name,
        description: row.description,
        body: row.body,
        enabled: row.enabled,
        updated_at: Some(timestamp(row.updated_at)),
    }
}

#[tonic::async_trait]
impl SkillApi for SkillRpc {
    #[tracing::instrument(skip_all, err)]
    async fn list_skills(
        &self,
        request: Request<pb::ListSkillsRequest>,
    ) -> Result<Response<pb::ListSkillsResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let rows = self.skills.process(ListSkills { guard }).await?;
        Ok(Response::new(pb::ListSkillsResponse {
            skills: rows.into_iter().map(skill).collect(),
        }))
    }

    #[tracing::instrument(skip_all, err)]
    async fn create_skill(
        &self,
        request: Request<pb::CreateSkillRequest>,
    ) -> Result<Response<pb::Skill>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let row = self
            .skills
            .process(CreateSkill {
                guard,
                name: body.name,
                description: body.description,
                body: body.body,
                enabled: body.enabled,
            })
            .await?;
        Ok(Response::new(skill(row)))
    }

    #[tracing::instrument(skip_all, err)]
    async fn update_skill(
        &self,
        request: Request<pb::UpdateSkillRequest>,
    ) -> Result<Response<pb::Skill>, Status> {
        let caller = base::rpc::caller(&request)?;
        let body = request.into_inner();
        let id = uuid(&body.id)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        let row = self
            .skills
            .process(UpdateSkill {
                guard,
                id,
                name: body.name,
                description: body.description,
                body: body.body,
                enabled: body.enabled,
            })
            .await?;
        Ok(Response::new(skill(row)))
    }

    #[tracing::instrument(skip_all, err)]
    async fn delete_skill(
        &self,
        request: Request<pb::DeleteSkillRequest>,
    ) -> Result<Response<pb::DeleteSkillResponse>, Status> {
        let caller = base::rpc::caller(&request)?;
        let id = uuid(&request.get_ref().id)?;
        let guard = guard::<_, ManageRule>(&self.resolver, caller, Organization).await?;
        self.skills.process(DeleteSkill { guard, id }).await?;
        Ok(Response::new(pb::DeleteSkillResponse {}))
    }
}
