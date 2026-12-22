//! The queries that are not simple: the claim, the episode list joined to
//! its live submission, the queue joined to its titles, what follows from
//! what a member watched, the searches, and AniDB's title list.

#![cfg(feature = "server")]
#![allow(clippy::unwrap_used)]

mod common;

use common::{member, pg};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use sqlx::PgPool;
use std::time::{Duration, SystemTime};
use stream::entities::db::anidb_title::{
    AnidbHit, AnidbTitleKind, AnidbTitleRow, DeleteStaleAnidbTitles, SearchAnidbTitles,
    UpsertAnidbTitles,
};
use stream::entities::db::episode::{EpisodeId, InsertEpisode, ListEpisodes, NameEpisodes};
use stream::entities::db::submission::{
    ClaimSubmission, InsertSubmission, ListSubmissions, QueueSubmission, SubmissionSource,
    SubmissionState,
};
use stream::entities::db::title::{InsertTitle, ListJustAdded, SearchTitles, TitleId, UpdateTitle};
use stream::entities::db::title_source::{Provider, UpsertTitleSource};
use stream::entities::db::watch::{
    ListContinueWatching, ListSimilarTitles, ListTitleWatches, ListWatchHistory, UpsertWatch,
};
use stream::model::LEASE;
use stream::services::utc;
use stream::utils::metadata::normalize;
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

/// Give the ready submission `id` a thumbnail.
async fn add_thumbnail(pool: &PgPool, id: Uuid) {
    sqlx::query(r#"UPDATE "stream"."submission" SET "thumbnail" = TRUE WHERE "id" = $1"#)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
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
    let ready = submission(&pool, watched, "ready").await;
    add_thumbnail(&pool, ready).await;
    let plain = episode(&pool, title, 4).await;
    submission(&pool, plain, "ready").await;
    submission(&pool, refused, "refused").await;
    let other = episode(&pool, self::title(&pool, "Other").await, 1).await;
    submission(&pool, other, "queued").await;

    let rows = pg(&pool).process(ListEpisodes { title }).await.unwrap();
    let listed: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.id,
                row.number,
                row.state,
                row.duration_ms,
                row.thumbnail_id,
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            (empty, 1, None, None, None),
            (
                watched,
                2,
                Some(SubmissionState::Ready),
                Some(1000),
                Some(ready),
            ),
            (refused, 3, None, None, None),
            (plain, 4, Some(SubmissionState::Ready), Some(1000), None),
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

/// A new title `name` of `category` with `tags`, holding episode 1, which
/// has a ready video.
async fn tagged(pool: &PgPool, name: &str, category: &str, tags: &[&str]) -> (TitleId, EpisodeId) {
    let id = title(pool, name).await;
    pg(pool)
        .process(UpdateTitle {
            id,
            name: name.into(),
            original_name: String::new(),
            synopsis: String::new(),
            year: None,
            category: category.into(),
            tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
        })
        .await
        .unwrap()
        .unwrap();
    let first = episode(pool, id, 1).await;
    submission(pool, first, "ready").await;
    (id, first)
}

/// Record that `member` was at `position_ms` of 1000 ms of `episode`,
/// `minutes` into the test.
async fn watch(
    pool: &PgPool,
    member: MemberId,
    episode: EpisodeId,
    position_ms: i64,
    minutes: u64,
) {
    pg(pool)
        .process(UpsertWatch {
            member,
            episode,
            position_ms,
            duration_ms: 1000,
            at: utc(SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60)),
        })
        .await
        .unwrap();
}

async fn continues(pool: &PgPool, member: MemberId) -> Vec<(TitleId, EpisodeId, i64)> {
    pg(pool)
        .process(ListContinueWatching {
            member,
            title: None,
            limit: 10,
        })
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.title_id, row.episode_id, row.position_ms))
        .collect()
}

#[sqlx::test(migrations = "../../migrations")]
async fn watching_goes_on_where_it_stopped_or_at_the_next_ready_episode(pool: PgPool) {
    let me = member(&pool, "me", false).await;
    let other = member(&pool, "other", false).await;
    let (tenbin, first) = tagged(&pool, "Tenbin", "", &[]).await;
    // Episode 2 has no video, episode 3 has one.
    episode(&pool, tenbin, 2).await;
    let third = episode(&pool, tenbin, 3).await;
    let video = submission(&pool, third, "ready").await;
    add_thumbnail(&pool, video).await;
    let (film, only) = tagged(&pool, "Film", "", &[]).await;

    watch(&pool, me, first, 899, 1).await;
    watch(&pool, me, only, 400, 2).await;
    watch(&pool, other, third, 500, 3).await;
    assert_eq!(
        continues(&pool, me).await,
        [(film, only, 400), (tenbin, first, 899)]
    );

    // The last tenth of a short video is its end.
    watch(&pool, me, first, 900, 4).await;
    watch(&pool, me, only, 1000, 5).await;
    assert_eq!(continues(&pool, me).await, [(tenbin, third, 0)]);
    // The thumbnail is of the episode they go on with.
    let of_tenbin = pg(&pool)
        .process(ListContinueWatching {
            member: me,
            title: Some(tenbin),
            limit: 1,
        })
        .await
        .unwrap();
    assert_eq!(of_tenbin[0].thumbnail_id, Some(video));

    watch(&pool, me, third, 1000, 6).await;
    assert_eq!(continues(&pool, me).await, []);
    assert_eq!(continues(&pool, other).await, [(tenbin, third, 500)]);

    // Going back to an earlier episode goes on from there.
    watch(&pool, me, first, 10, 7).await;
    assert_eq!(continues(&pool, me).await, [(tenbin, first, 10)]);
    let of_film = pg(&pool)
        .process(ListContinueWatching {
            member: me,
            title: Some(film),
            limit: 1,
        })
        .await
        .unwrap();
    assert_eq!(of_film, []);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_unfinished_episode_without_a_video_is_left_out(pool: PgPool) {
    let me = member(&pool, "me", false).await;
    let title = title(&pool, "Tenbin").await;
    let removed = episode(&pool, title, 1).await;
    watch(&pool, me, removed, 100, 1).await;
    assert_eq!(continues(&pool, me).await, []);
}

#[sqlx::test(migrations = "../../migrations")]
async fn similar_titles_share_the_most_watched_tags(pool: PgPool) {
    let me = member(&pool, "me", false).await;
    let other = member(&pool, "other", false).await;
    let (_, a) = tagged(&pool, "Watched A", "Anime", &["action", "elf"]).await;
    let (_, b) = tagged(&pool, "Watched B", "Anime", &["action"]).await;
    let (category_only, _) = tagged(&pool, "Category", "Anime", &["cooking"]).await;
    let (both, _) = tagged(&pool, "Both", "Anime", &["elf", "action"]).await;
    let (elf, _) = tagged(&pool, "Elf", "Film", &["elf"]).await;
    let (_, theirs) = tagged(&pool, "Unrelated", "Film", &["cooking"]).await;
    tagged(&pool, "Plain", "", &[]).await;
    let unready = title(&pool, "Unready").await;
    sqlx::query(r#"UPDATE "stream"."title" SET "tags" = $2 WHERE "id" = $1"#)
        .bind(unready.0)
        .bind(vec!["action"])
        .execute(&pool)
        .await
        .unwrap();
    episode(&pool, unready, 1).await;
    watch(&pool, me, a, 1, 1).await;
    watch(&pool, me, b, 1, 2).await;
    watch(&pool, other, theirs, 1, 3).await;

    let similar = |member, limit| {
        let db = pg(&pool);
        async move {
            db.process(ListSimilarTitles { member, limit })
                .await
                .unwrap()
        }
    };
    // Both: action 2 + elf 1 + Anime 2; Category: Anime 2; Elf: elf 1.
    assert_eq!(similar(me, 10).await, [both, category_only, elf]);
    assert_eq!(similar(me, 1).await, [both]);
    // The other member watched one film about cooking.
    assert_eq!(similar(other, 10).await, [category_only, elf]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_watched_title_is_in_the_history_once(pool: PgPool) {
    let me = member(&pool, "me", false).await;
    let other = member(&pool, "other", false).await;
    let (tenbin, first) = tagged(&pool, "Tenbin", "", &[]).await;
    let second = episode(&pool, tenbin, 2).await;
    let (film, only) = tagged(&pool, "Film", "", &[]).await;
    watch(&pool, me, second, 1, 1).await;
    watch(&pool, me, only, 1, 2).await;
    watch(&pool, me, first, 1000, 3).await;
    watch(&pool, other, second, 1, 4).await;

    let history: Vec<_> = pg(&pool)
        .process(ListWatchHistory { member: me })
        .await
        .unwrap()
        .into_iter()
        .map(|row| {
            (
                row.title_id,
                row.episode_id,
                row.number,
                row.episodes_watched,
            )
        })
        .collect();
    assert_eq!(history, [(tenbin, first, 1, 2), (film, only, 1, 1)]);

    let watched: Vec<_> = pg(&pool)
        .process(ListTitleWatches {
            member: me,
            title: tenbin,
        })
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.episode_id, row.position_ms, row.finished))
        .collect();
    assert_eq!(watched, [(first, 1000, true), (second, 1, false)]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn titles_are_found_by_name_alias_category_and_tag(pool: PgPool) {
    let (frieren, _) = tagged(&pool, "Frieren", "Anime", &["elf"]).await;
    let (percent, _) = tagged(&pool, "At 100% power", "", &["frieren fan"]).await;
    let (thousand, _) = tagged(&pool, "1000 frames", "Film", &[]).await;
    pg(&pool)
        .process(UpsertTitleSource {
            title: frieren,
            provider: Provider::Anidb,
            reference: "17617".into(),
            aliases: vec!["Sousou no Frieren".into()],
            suggested_category: String::new(),
            suggested_tags: Vec::new(),
            episode_names: Vec::new(),
            at: utc(SystemTime::now()),
        })
        .await
        .unwrap();
    let search = |pattern: &str, prefix: &str| {
        let query = SearchTitles {
            pattern: pattern.into(),
            prefix: prefix.into(),
            limit: 10,
        };
        let db = pg(&pool);
        async move { db.process(query).await.unwrap() }
    };
    // "At 100% power" comes first by name, but "Frieren" starts with it.
    assert_eq!(search("%frieren%", "frieren%").await, [frieren, percent]);
    assert_eq!(search("%sousou%", "sousou%").await, [frieren]);
    assert_eq!(search("%ELF%", "ELF%").await, [frieren]);
    assert_eq!(search("%film%", "film%").await, [thousand]);
    assert_eq!(search(r"%100\%%", r"100\%%").await, [percent]);
    assert_eq!(search("%nothing%", "nothing%").await, []);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_title_whose_video_was_ready_last_is_just_added(pool: PgPool) {
    let (old, _) = tagged(&pool, "Old", "", &[]).await;
    let (new, _) = tagged(&pool, "New", "", &[]).await;
    let queued = episode(&pool, title(&pool, "Queued").await, 1).await;
    submission(&pool, queued, "queued").await;
    let added = |limit| {
        let db = pg(&pool);
        async move { db.process(ListJustAdded { limit }).await.unwrap() }
    };
    assert_eq!(added(10).await, [new, old]);
    let next = episode(&pool, old, 2).await;
    submission(&pool, next, "ready").await;
    assert_eq!(added(10).await, [old, new]);
    assert_eq!(added(1).await, [old]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_unnamed_episodes_of_the_title_are_named(pool: PgPool) {
    let tenbin = title(&pool, "Tenbin").await;
    let other = title(&pool, "Other").await;
    episode(&pool, tenbin, 1).await;
    episode(&pool, tenbin, 3).await;
    episode(&pool, other, 1).await;
    pg(&pool)
        .process(InsertEpisode {
            id: EpisodeId::generate(),
            title: tenbin,
            number: 2,
            name: "Mine".into(),
        })
        .await
        .unwrap();
    pg(&pool)
        .process(NameEpisodes {
            title: tenbin,
            numbers: vec![1, 2, 9],
            names: vec!["One".into(), "Two".into(), "Nine".into()],
        })
        .await
        .unwrap();
    let names = |title| {
        let db = pg(&pool);
        async move {
            let rows = db.process(ListEpisodes { title }).await.unwrap();
            rows.into_iter().map(|row| row.name).collect::<Vec<_>>()
        }
    };
    assert_eq!(names(tenbin).await, ["One", "Mine", ""]);
    assert_eq!(names(other).await, [""]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_load_replaces_the_anidb_titles(pool: PgPool) {
    let row = |aid, kind, title: &str| AnidbTitleRow {
        aid,
        kind,
        language: "en".into(),
        title: title.into(),
        normalized: normalize(title),
    };
    let load = |rows, minutes: u64| {
        let db = pg(&pool);
        async move {
            let at = utc(SystemTime::UNIX_EPOCH + Duration::from_secs(minutes * 60));
            db.process(UpsertAnidbTitles { rows, at }).await.unwrap();
            db.process(DeleteStaleAnidbTitles { before: at })
                .await
                .unwrap();
        }
    };
    let search = |query: &str| {
        let db = pg(&pool);
        let normalized = normalize(query);
        async move {
            db.process(SearchAnidbTitles {
                normalized,
                limit: 10,
            })
            .await
            .unwrap()
        }
    };
    let hit = |aid, name: &str, matched: &str| AnidbHit {
        aid,
        name: name.into(),
        matched: matched.into(),
    };
    let first = vec![
        row(1, AnidbTitleKind::Main, "Seikai no Monshou"),
        row(1, AnidbTitleKind::Official, "Crest of the Stars"),
        row(2, AnidbTitleKind::Main, "Star"),
        row(2, AnidbTitleKind::Synonym, "Star Star"),
        row(3, AnidbTitleKind::Main, "Gone"),
    ];
    load(first, 1).await;
    // The shortest match first, each anime once under its main title.
    assert_eq!(
        search("star!").await,
        [
            hit(2, "Star", "Star"),
            hit(1, "Seikai no Monshou", "Crest of the Stars"),
        ]
    );
    assert_eq!(search("gone").await, [hit(3, "Gone", "Gone")]);

    let second = vec![
        row(1, AnidbTitleKind::Main, "Seikai no Monshou"),
        row(2, AnidbTitleKind::Main, "Star"),
    ];
    load(second, 2).await;
    assert_eq!(search("star").await, [hit(2, "Star", "Star")]);
    assert_eq!(search("gone").await, []);
    assert_eq!(
        search("monshou").await,
        [hit(1, "Seikai no Monshou", "Seikai no Monshou")]
    );
}
