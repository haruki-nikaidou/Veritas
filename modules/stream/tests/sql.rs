//! The submission queries that are not simple: the claim, the episode list
//! joined to its live submission, and the queue joined to its titles.

#![cfg(feature = "server")]
#![allow(clippy::unwrap_used)]

mod common;

use common::{member, pg};
use kanau::processor::Processor;
use sqlx::PgPool;
use std::time::SystemTime;
use stream::entities::db::episode::{EpisodeId, InsertEpisode, ListEpisodes};
use stream::entities::db::submission::{
    ClaimSubmission, InsertSubmission, ListSubmissions, QueueSubmission, SubmissionSource,
    SubmissionState,
};
use stream::entities::db::title::{InsertTitle, TitleId};
use stream::model::LEASE;
use stream::services::utc;
use uuid::Uuid;

async fn title(pool: &PgPool, name: &str) -> TitleId {
    pg(pool)
        .process(InsertTitle {
            id: TitleId::generate(),
            name: name.into(),
        })
        .await
        .unwrap()
        .id
}

async fn episode(pool: &PgPool, title: TitleId, number: i32) -> EpisodeId {
    pg(pool)
        .process(InsertEpisode {
            id: EpisodeId::generate(),
            title,
            number,
            name: String::new(),
        })
        .await
        .unwrap()
        .id
}

/// A submission of `episode` in `state`, as its columns require.
async fn submission(pool: &PgPool, episode: EpisodeId, state: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        r#"INSERT INTO "stream"."submission" ("id", "episode_id", "source", "size_bytes",
               "state", "refusal", "duration_ms", "ended_at")
           VALUES ($1, $2, 'upload', 10, $3,
               CASE WHEN $3 = 'refused' THEN 'container' END,
               CASE WHEN $3 = 'ready' THEN 1000 END,
               CASE WHEN $3 IN ('ready', 'refused') THEN now() END)"#,
    )
    .bind(id)
    .bind(episode.0)
    .bind(state)
    .execute(pool)
    .await
    .unwrap();
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_oldest_queued_submission_is_claimed_once(pool: PgPool) {
    let member = member(&pool, "root", false).await;
    let db = pg(&pool);
    let title = title(&pool, "Tenbin").await;
    let mut queued = Vec::new();
    for number in 1..=2 {
        let episode = episode(&pool, title, number).await;
        let inserted = db
            .process(InsertSubmission {
                id: Uuid::now_v7(),
                episode,
                member,
                source: SubmissionSource::Upload,
                label: String::new(),
                size_bytes: 10,
                at: utc(SystemTime::now()),
            })
            .await
            .unwrap();
        db.process(QueueSubmission {
            id: inserted.id,
            received_bytes: 10,
        })
        .await
        .unwrap();
        queued.push(inserted.id);
    }
    let claim = || ClaimSubmission {
        lease: Uuid::now_v7(),
        expires_at: utc(SystemTime::now() + LEASE),
    };
    let (first, second) = tokio::join!(db.process(claim()), db.process(claim()));
    let mut claimed: Vec<_> = [first.unwrap(), second.unwrap()]
        .into_iter()
        .flatten()
        .collect();
    claimed.sort_by_key(|submission| submission.created_at);
    assert_eq!(claimed.len(), 2);
    assert_eq!(claimed[0].id, queued[0]);
    assert_eq!(claimed[1].id, queued[1]);
    assert_ne!(claimed[0].lease_id, claimed[1].lease_id);
    for submission in &claimed {
        assert_eq!(submission.state, SubmissionState::Packaging);
        assert_eq!(submission.attempts, 1);
    }
    assert!(db.process(claim()).await.unwrap().is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_episode_is_listed_once_with_its_live_submission(pool: PgPool) {
    let title = title(&pool, "Tenbin").await;
    let watched = episode(&pool, title, 2).await;
    let empty = episode(&pool, title, 1).await;
    let refused = episode(&pool, title, 3).await;
    submission(&pool, watched, "refused").await;
    submission(&pool, watched, "ready").await;
    submission(&pool, refused, "refused").await;
    let other = episode(&pool, self::title(&pool, "Other").await, 1).await;
    submission(&pool, other, "queued").await;

    let rows = pg(&pool).process(ListEpisodes { title }).await.unwrap();
    let listed: Vec<_> = rows
        .iter()
        .map(|row| (row.id, row.number, row.state, row.duration_ms))
        .collect();
    assert_eq!(
        listed,
        [
            (empty, 1, None, None),
            (watched, 2, Some(SubmissionState::Ready), Some(1000)),
            (refused, 3, None, None),
        ]
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn submissions_are_listed_with_their_title_and_episode(pool: PgPool) {
    let tenbin = title(&pool, "Tenbin").await;
    let other = title(&pool, "Other").await;
    let first = submission(&pool, episode(&pool, tenbin, 4).await, "queued").await;
    let second = submission(&pool, episode(&pool, other, 7).await, "refused").await;

    let rows = pg(&pool)
        .process(ListSubmissions { limit: 10 })
        .await
        .unwrap();
    let listed: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.id,
                row.title_name.as_str(),
                row.episode_number,
                row.state,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (second, "Other", 7, SubmissionState::Refused),
            (first, "Tenbin", 4, SubmissionState::Queued),
        ]
    );
    let one = pg(&pool)
        .process(ListSubmissions { limit: 1 })
        .await
        .unwrap();
    assert_eq!(one.len(), 1);
}
