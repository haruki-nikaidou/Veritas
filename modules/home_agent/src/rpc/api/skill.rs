//! `app.home_agent.api.SkillService`.

use super::use_guard;
use crate::services::skills::{DeleteSkill, GetSkill, ListSkills, SaveSkill, SkillService};
use crate::utils::skill_file::SkillFile;
use app_protobuf::home_agent::api as pb;
use app_protobuf::home_agent::api::skill_service_server::SkillService as SkillApi;
use kanau::processor::Processor;
use membership::services::resolver::PermissionResolver;
use tonic::{Request, Response, Status};

/// The member's skills over gRPC.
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

fn skill(skill: SkillFile) -> pb::Skill {
    pb::Skill {
        name: skill.name,
        description: skill.description,
        body: skill.body,
        enabled: skill.enabled,
    }
}

#[tonic::async_trait]
impl SkillApi for SkillRpc {
    #[tracing::instrument(name = "grpc:SkillService.ListSkills", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn list_skills(
        &self,
        request: Request<pb::ListSkillsRequest>,
    ) -> Result<Response<pb::ListSkillsResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let skills = self.skills.process(ListSkills { guard }).await?;
        Ok(Response::new(pb::ListSkillsResponse {
            skills: skills
                .into_iter()
                .map(|skill| pb::SkillSummary {
                    name: skill.name,
                    description: skill.description,
                    enabled: skill.enabled,
                })
                .collect(),
        }))
    }

    #[tracing::instrument(name = "grpc:SkillService.GetSkill", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn get_skill(
        &self,
        request: Request<pb::GetSkillRequest>,
    ) -> Result<Response<pb::Skill>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let name = request.into_inner().name;
        let found = self.skills.process(GetSkill { guard, name }).await?;
        Ok(Response::new(skill(found)))
    }

    #[tracing::instrument(name = "grpc:SkillService.SaveSkill", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn save_skill(
        &self,
        request: Request<pb::SaveSkillRequest>,
    ) -> Result<Response<pb::Skill>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let body = request.into_inner();
        let given = body.skill.ok_or(base::Error::InvalidInput)?;
        let saved = self
            .skills
            .process(SaveSkill {
                guard,
                skill: SkillFile {
                    name: given.name,
                    description: given.description,
                    enabled: given.enabled,
                    body: given.body,
                },
                create: body.create,
            })
            .await?;
        Ok(Response::new(skill(saved)))
    }

    #[tracing::instrument(name = "grpc:SkillService.DeleteSkill", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn delete_skill(
        &self,
        request: Request<pb::DeleteSkillRequest>,
    ) -> Result<Response<pb::DeleteSkillResponse>, Status> {
        let guard = use_guard(&self.resolver, &request).await?;
        let name = request.into_inner().name;
        let deleted = self.skills.process(DeleteSkill { guard, name }).await?;
        Ok(Response::new(pb::DeleteSkillResponse { deleted }))
    }
}
