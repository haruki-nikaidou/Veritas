//! Subtitles added from a member's storage, against in-memory buckets.

#![cfg(feature = "server")]
#![allow(clippy::unwrap_used)]

mod common;

use common::{Env, Media, env, key, member, pg};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use object_store::ObjectStore;
use service_storage::entities::db::quota::UpsertMemberQuota;
use service_storage::services::grant::{Grant, GrantAccess, IssueGrant};
use sqlx::PgPool;
use std::time::SystemTime;
use stream::entities::db::episode::EpisodeId;
use stream::entities::db::subtitle::SubtitleEntity;
use stream::entities::db::title::TitleId;
use stream::error::Error;
use stream::model::MAX_SUBTITLE_BYTES;
use stream::services::library::{CreateEpisode, GetEpisode, ListSubtitledEpisodes};
use stream::services::subtitle::AddGrantedSubtitle;
use stream::services::utc;
use tokio_stream::StreamExt;
use uuid::Uuid;

const ASS: &[u8] = b"[Events]\n\
    Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\
    Dialogue: 0,0:00:01.50,0:00:03.00,Default,,0,0,0,,{\\an8}Hello\\Nthere\n";
const VTT: &[u8] = b"WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nhi\n";

impl Env {
    async fn add(
        &self,
        episode: EpisodeId,
        language: &str,
        grant: Grant,
    ) -> Result<SubtitleEntity, Error> {
        self.library
            .process(AddGrantedSubtitle {
                guard: self.manage().await,
                episode,
                language: language.into(),
                label: "Signs".into(),
                grant,
            })
            .await
    }

    async fn subtitles(&self, episode: EpisodeId) -> Vec<SubtitleEntity> {
        self.library
            .process(GetEpisode {
                guard: self.watch().await,
                id: episode,
            })
            .await
            .unwrap()
            .subtitles
    }

    /// The bodies of the files the platform bucket holds.
    async fn platform_files(&self) -> Vec<Vec<u8>> {
        use object_store::ObjectStoreExt;
        let mut listed = self.platform.list(None);
        let mut bodies = Vec::new();
        while let Some(object) = listed.next().await {
            let body = self.platform.get(&object.unwrap().location).await.unwrap();
            bodies.push(body.bytes().await.unwrap().to_vec());
        }
        bodies
    }

    async fn allow(&self, member: MemberId, limit_bytes: i64) {
        pg(&self.pool)
            .process(UpsertMemberQuota {
                member,
                limit_bytes,
                at: utc(SystemTime::now()),
            })
            .await
            .unwrap();
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_granted_file_becomes_a_subtitle_of_the_episode(pool: PgPool) {
    let env = env(pool).await;
    let (_, episode) = env.episode("Tenbin").await;
    let grant = env.granted(env.member, "out.v2/ep01.ass", ASS).await;
    let added = env.add(episode, "en-US", grant).await.unwrap();

    let subtitles = env.subtitles(episode).await;
    assert_eq!(subtitles.len(), 1);
    assert_eq!(subtitles[0].id, added.id);
    assert_eq!(subtitles[0].language, "en-US");
    assert_eq!(subtitles[0].label, "Signs");
    let stored = b"WEBVTT\n\n00:00:01.500 --> 00:00:03.000\nHello\nthere\n\n".to_vec();
    assert_eq!(env.platform_files().await, [stored]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_titles_episodes_are_listed_each_with_its_own_subtitles(pool: PgPool) {
    let env = env(pool).await;
    let (title, first) = env.episode("Tenbin").await;
    let (_, elsewhere) = env.episode("Another").await;
    let mut episodes = vec![first];
    for number in [2, 3] {
        let created = env
            .library
            .process(CreateEpisode {
                guard: env.manage().await,
                title,
                number,
                name: String::new(),
            })
            .await
            .unwrap();
        episodes.push(created.episode.id);
    }
    let grant = env.granted(env.member, "a.vtt", VTT).await;
    for (episode, language) in [
        (episodes[0], "ja"),
        (episodes[0], "en"),
        (episodes[2], "de"),
        (elsewhere, "fr"),
    ] {
        env.add(episode, language, grant.clone()).await.unwrap();
    }

    let listed = env
        .library
        .process(ListSubtitledEpisodes {
            guard: env.watch().await,
            title,
        })
        .await
        .unwrap();
    let listed: Vec<(EpisodeId, Vec<&str>)> = listed
        .iter()
        .map(|listed| {
            let languages = listed.subtitles.iter().map(|s| s.language.as_str());
            (listed.episode.episode.id, languages.collect())
        })
        .collect();
    assert_eq!(
        listed,
        [
            (episodes[0], vec!["en", "ja"]),
            (episodes[1], vec![]),
            (episodes[2], vec!["de"]),
        ]
    );

    let unknown = env
        .library
        .process(ListSubtitledEpisodes {
            guard: env.watch().await,
            title: TitleId(Uuid::now_v7()),
        })
        .await;
    assert!(
        matches!(unknown, Err(Error::Internal(base::Error::NotFound))),
        "{unknown:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_file_that_cannot_be_used_adds_nothing(pool: PgPool) {
    let env = env(pool).await;
    let (_, episode) = env.episode("Tenbin").await;

    let srt = env.granted(env.member, "a.srt", b"1").await;
    let refused = env.add(episode, "ja", srt).await;
    assert!(
        matches!(refused, Err(Error::Subtitle("subtitle_extension"))),
        "{refused:?}"
    );

    let empty = env.granted(env.member, "empty.vtt", b"").await;
    let refused = env.add(episode, "ja", empty).await;
    assert!(
        matches!(refused, Err(Error::Subtitle("subtitle_not_webvtt"))),
        "{refused:?}"
    );

    let vtt = env.granted(env.member, "a.vtt", VTT).await;
    let refused = env.add(episode, "japanese", vtt.clone()).await;
    assert!(
        matches!(refused, Err(Error::Internal(base::Error::InvalidInput))),
        "{refused:?}"
    );
    let refused = env.add(EpisodeId(Uuid::now_v7()), "ja", vtt).await;
    assert!(
        matches!(refused, Err(Error::Internal(base::Error::NotFound))),
        "{refused:?}"
    );

    assert!(env.subtitles(episode).await.is_empty());
    assert!(env.platform_files().await.is_empty());
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_granted_subtitle_is_at_most_2_mib(pool: PgPool) {
    let env = env(pool).await;
    env.allow(env.member, 10 * 1024 * 1024).await;
    let (_, episode) = env.episode("Tenbin").await;
    let mut body = VTT.to_vec();
    body.resize(MAX_SUBTITLE_BYTES, b'\n');
    let largest: &'static [u8] = body.clone().leak();
    body.push(b'\n');
    let over: &'static [u8] = body.leak();

    let grant = env.granted(env.member, "over.vtt", over).await;
    let refused = env.add(episode, "ja", grant).await;
    assert!(matches!(refused, Err(Error::TooLarge)), "{refused:?}");

    let grant = env.granted(env.member, "largest.vtt", largest).await;
    env.add(episode, "ja", grant).await.unwrap();
    assert_eq!(env.platform_files().await, [largest]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_file_of_the_callers_own_is_added(pool: PgPool) {
    let env = env(pool).await;
    let (_, episode) = env.episode("Tenbin").await;
    let other = member(&env.pool, "other", false).await;
    let theirs = env.granted(other, "theirs.vtt", VTT).await;
    let directory = Grant::Token(
        env.grants
            .process(IssueGrant::<Media>::directory(
                env.member,
                "subs/".into(),
                GrantAccess::Read,
                "test:label".into(),
            ))
            .await
            .unwrap(),
    );
    let removed = Grant::Token(
        env.grants
            .process(IssueGrant::<Media>::file(
                env.member,
                &key("removed.vtt"),
                GrantAccess::Read,
                "test:label".into(),
            ))
            .await
            .unwrap(),
    );
    for grant in [theirs, directory] {
        let denied = env.add(episode, "ja", grant).await;
        assert!(
            matches!(denied, Err(Error::Internal(base::Error::PermissionsDenied))),
            "{denied:?}"
        );
    }
    let missing = env.add(episode, "ja", removed).await;
    assert!(
        matches!(
            missing,
            Err(Error::Storage(service_storage::error::Error::Internal(
                base::Error::NotFound
            )))
        ),
        "{missing:?}"
    );
    assert!(env.subtitles(episode).await.is_empty());
}
