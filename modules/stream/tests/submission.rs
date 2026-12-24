//! Submissions from grant to end, against in-memory buckets: the receive,
//! the claim, the leases, the end and the jobs for lost work.

#![cfg(feature = "server")]
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use common::{Env, env, env_on, member, redis_apart};
use kanau::processor::Processor;
use service_storage::services::grant::Grant;
use sqlx::PgPool;
use std::time::{Duration, SystemTime};
use stream::entities::db::episode::EpisodeId;
use stream::entities::db::submission::{SubmissionRow, SubmissionState};
use stream::entities::redis::agent::{AGENT_KEY, AGENT_SEEN};
use stream::error::Error;
use stream::hooks::expired::RequeueExpiredSubmissions;
use stream::hooks::lost_receives::FailLostReceives;
use stream::model::{Chapter, Failure, LEASE, Refusal, Track, TrackKind};
use stream::services::packaging::{Claim, Finish, Outcome, Report, WorkOrder};
use stream::services::playback::{GetPlayback, MediaPlaylist};
use stream::services::submission::{AgentOnline, GetSubmission, LOST_AFTER, Submit};
use stream::services::thumbnail::GetThumbnail;
use stream::services::utc;
use uuid::Uuid;
use wakuwaku::CronTick;

const FILE: &[u8] = b"matroska!";
const VIDEO_PLAYLIST: &[u8] = b"#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-MAP:URI=\"video.m4s\",BYTERANGE=\"2@0\"\n#EXTINF:1.000000,\n#EXT-X-BYTERANGE:2@2\nvideo.m4s\n#EXT-X-ENDLIST\n";

fn track(kind: TrackKind, codec: &str, codec_string: &str, size_bytes: u64) -> Track {
    Track {
        kind,
        position: 0,
        codec: codec.into(),
        codec_string: codec_string.into(),
        language: "jpn".into(),
        name: String::new(),
        channels: if kind == TrackKind::Audio { 2 } else { 0 },
        width: if kind == TrackKind::Video { 1920 } else { 0 },
        height: if kind == TrackKind::Video { 1080 } else { 0 },
        bits_per_second: 1000,
        size_bytes,
    }
}

fn packaged() -> Outcome {
    Outcome::Packaged {
        duration_ms: 60_000,
        tracks: vec![
            track(TrackKind::Video, "av1", "av01.0.08M.10", 4),
            track(TrackKind::Audio, "flac", "fLaC", 3),
        ],
        chapters: vec![Chapter {
            start_ms: 0,
            title: "Opening".into(),
        }],
        thumbnail: true,
    }
}

impl Env {
    async fn submit(&self, episode: EpisodeId, grant: Grant) -> Result<Uuid, Error> {
        self.submissions
            .process(Submit {
                guard: self.manage().await,
                episode,
                grant,
            })
            .await
            .map(|submission| submission.id)
    }

    async fn row(&self, id: Uuid) -> SubmissionRow {
        self.submissions
            .process(GetSubmission {
                guard: self.manage().await,
                id,
            })
            .await
            .unwrap()
    }

    /// Wait until the file of `id` is received.
    async fn queued(&self, id: Uuid) {
        for _ in 0..200 {
            if self.row(id).await.state != SubmissionState::Receiving {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(self.row(id).await.state, SubmissionState::Queued);
    }

    async fn claim(&self) -> Option<WorkOrder> {
        self.submissions
            .process(Claim {
                guard: self.agent().await,
                version: "test".into(),
            })
            .await
            .unwrap()
    }

    async fn finish(&self, order: &WorkOrder, outcome: Outcome) -> Result<(), Error> {
        self.submissions
            .process(Finish {
                guard: self.agent().await,
                submission: order.id,
                lease: order.lease,
                outcome,
            })
            .await
    }

    /// Submit a granted file for a new title's episode 1 and wait until it
    /// is queued.
    async fn queued_submission(&self, title: &str) -> (EpisodeId, Uuid) {
        let (_, episode) = self.episode(title).await;
        let grant = self
            .granted(self.member, &format!("{title}.mkv"), FILE)
            .await;
        let id = self.submit(episode, grant).await.unwrap();
        self.queued(id).await;
        (episode, id)
    }

    async fn put_media(&self, id: Uuid) {
        let prefix = format!("media/{id}");
        self.put_platform(&format!("{prefix}/video.m4s"), b"vvvv")
            .await;
        self.put_platform(&format!("{prefix}/video.m3u8"), VIDEO_PLAYLIST)
            .await;
        self.put_platform(&format!("{prefix}/audio-0.m4s"), b"aaa")
            .await;
        self.put_platform(&format!("{prefix}/audio-0.m3u8"), b"#EXTM3U\n")
            .await;
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_granted_file_is_received_packaged_and_ready(pool: PgPool) {
    let env = env(pool).await;
    let (episode, id) = env.queued_submission("Tenbin").await;
    use object_store::ObjectStoreExt;
    let received = env
        .platform
        .get(&object_store::path::Path::from(format!("incoming/{id}")))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(received.as_ref(), FILE);

    let order = env.claim().await.unwrap();
    assert_eq!(order.id, id);
    assert_eq!(order.source_path, format!("incoming/{id}"));
    assert_eq!(order.size_bytes, FILE.len() as u64);
    assert_eq!(order.output_prefix, format!("media/{id}/"));
    env.put_media(id).await;
    env.put_platform(&format!("media/{id}/thumbnail.jpg"), b"a jpeg")
        .await;
    env.finish(&order, packaged()).await.unwrap();

    assert_eq!(env.row(id).await.state, SubmissionState::Ready);
    assert!(!env.holds(&format!("incoming/{id}")).await);
    let playback = env
        .playback
        .process(GetPlayback {
            guard: env.watch().await,
            episode,
        })
        .await
        .unwrap();
    assert_eq!(playback.audio.len(), 1);
    assert_eq!(playback.audio[0].codec, "flac");
    assert_eq!(playback.chapters.len(), 1);
    assert_eq!(playback.episode.duration_ms, Some(60_000));
    assert_eq!(playback.episode.thumbnail, Some(id));
    let thumbnail = env
        .library
        .process(GetThumbnail {
            guard: env.watch().await,
            thumbnail: id,
        })
        .await
        .unwrap();
    assert_eq!(thumbnail.as_ref(), b"a jpeg");

    let playlist = env
        .playback
        .process(MediaPlaylist {
            guard: env.watch().await,
            episode,
            track: "video".into(),
        })
        .await
        .unwrap();
    let url = format!("https://signed.test/media/{id}/video.m4s");
    assert!(playlist.contains(&format!("#EXT-X-MAP:URI=\"{url}\",BYTERANGE=\"2@0\"")));
    for line in playlist.lines().filter(|line| !line.starts_with('#')) {
        assert_eq!(line, url);
    }
    let missing = env
        .playback
        .process(MediaPlaylist {
            guard: env.watch().await,
            episode,
            track: "audio-1".into(),
        })
        .await;
    assert!(
        matches!(missing, Err(Error::Internal(base::Error::NotFound))),
        "{missing:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_video_is_ready_without_the_thumbnail_it_lacks(pool: PgPool) {
    let env = env(pool).await;
    let (episode, id) = env.queued_submission("Tenbin").await;
    let order = env.claim().await.unwrap();
    env.put_media(id).await;
    env.finish(&order, packaged()).await.unwrap();

    let playback = env
        .playback
        .process(GetPlayback {
            guard: env.watch().await,
            episode,
        })
        .await
        .unwrap();
    assert_eq!(playback.episode.thumbnail, None);
    let missing = env
        .library
        .process(GetThumbnail {
            guard: env.watch().await,
            thumbnail: id,
        })
        .await;
    assert!(
        matches!(missing, Err(Error::Internal(base::Error::NotFound))),
        "{missing:?}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_episode_takes_one_video(pool: PgPool) {
    let env = env(pool).await;
    let (episode, _) = env.queued_submission("Tenbin").await;
    let grant = env.granted(env.member, "again.mkv", FILE).await;
    let again = env.submit(episode, grant).await;
    assert!(matches!(again, Err(Error::EpisodeBusy)), "{again:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_refusal_ends_the_submission_and_frees_the_episode(pool: PgPool) {
    let env = env(pool).await;
    let (episode, id) = env.queued_submission("Tenbin").await;
    let order = env.claim().await.unwrap();
    env.finish(
        &order,
        Outcome::Refused {
            refusal: Refusal::VideoCodec,
            detail: "H264 <b>".into(),
        },
    )
    .await
    .unwrap();

    let row = env.row(id).await;
    assert_eq!(row.state, SubmissionState::Refused);
    assert_eq!(row.refusal, Some(Refusal::VideoCodec));
    assert_eq!(row.refusal_detail, "264b");
    assert!(!env.holds(&format!("incoming/{id}")).await);
    // A retried finish whose answer was lost is accepted again.
    env.finish(&order, Outcome::Failed(Failure::Agent))
        .await
        .unwrap();
    assert_eq!(env.row(id).await.state, SubmissionState::Refused);

    let grant = env.granted(env.member, "again.mkv", FILE).await;
    env.submit(episode, grant).await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_finish_without_its_files_fails(pool: PgPool) {
    let env = env(pool).await;
    let (_, id) = env.queued_submission("Tenbin").await;
    let order = env.claim().await.unwrap();
    env.put_platform(&format!("media/{id}/video.m4s"), b"vvvv")
        .await;
    env.finish(&order, packaged()).await.unwrap();

    let row = env.row(id).await;
    assert_eq!(row.state, SubmissionState::Failed);
    assert_eq!(row.failure, Some(Failure::Upload));
    assert!(!env.holds(&format!("media/{id}/video.m4s")).await);
    assert!(!env.holds(&format!("incoming/{id}")).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_report_with_an_old_lease_is_refused(pool: PgPool) {
    let env = &env(pool).await;
    let (_, id) = env.queued_submission("Tenbin").await;
    let order = env.claim().await.unwrap();
    let report = |lease| async move {
        env.submissions
            .process(Report {
                guard: env.agent().await,
                submission: id,
                lease,
                progress: "splitting".repeat(50),
            })
            .await
    };
    report(order.lease).await.unwrap();
    assert_eq!(env.row(id).await.progress.chars().count(), 200);
    let stale = report(Uuid::now_v7()).await;
    assert!(matches!(stale, Err(Error::LeaseLost)), "{stale:?}");
    let finish = env
        .finish(
            &WorkOrder {
                lease: Uuid::now_v7(),
                ..order
            },
            packaged(),
        )
        .await;
    assert!(matches!(finish, Err(Error::LeaseLost)), "{finish:?}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_agent_stays_connected_while_it_packages(pool: PgPool) {
    // The other tests' claims mark the agent in the shared database.
    let env = env_on(pool, redis_apart().await).await;
    let (_, id) = env.queued_submission("Tenbin").await;
    let expire = || async {
        env.redis
            .process(AGENT_SEEN.remove(AGENT_KEY))
            .await
            .unwrap();
        assert!(!env.submissions.process(AgentOnline).await.unwrap());
    };

    expire().await;
    let order = env.claim().await.unwrap();
    assert!(env.submissions.process(AgentOnline).await.unwrap());

    expire().await;
    env.submissions
        .process(Report {
            guard: env.agent().await,
            submission: id,
            lease: order.lease,
            progress: "splitting".into(),
        })
        .await
        .unwrap();
    assert!(env.submissions.process(AgentOnline).await.unwrap());

    expire().await;
    env.finish(&order, Outcome::Failed(Failure::Agent))
        .await
        .unwrap();
    assert!(env.submissions.process(AgentOnline).await.unwrap());
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_expired_submission_is_requeued_then_failed(pool: PgPool) {
    let env = env(pool).await;
    let (_, id) = env.queued_submission("Tenbin").await;
    let job = RequeueExpiredSubmissions::new(env.submissions.clone());
    for attempt in 1..=3 {
        let order = env
            .claim()
            .await
            .unwrap_or_else(|| panic!("attempt {attempt} claimed nothing"));
        assert_eq!(order.id, id);
        job.process(CronTick {
            run: 0,
            fired_at: SystemTime::now() + LEASE * 2,
        })
        .await
        .unwrap();
    }
    let row = env.row(id).await;
    assert_eq!(row.state, SubmissionState::Failed);
    assert_eq!(row.failure, Some(Failure::AgentLost));
    assert!(env.claim().await.is_none());
    assert!(!env.holds(&format!("incoming/{id}")).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_lost_receive_is_failed(pool: PgPool) {
    let env = env(pool).await;
    let (_, episode) = env.episode("Tenbin").await;
    let id = Uuid::now_v7();
    let long_ago = utc(SystemTime::now() - LOST_AFTER * 2);
    sqlx::query(
        r#"INSERT INTO "stream"."submission" ("id", "episode_id", "member_id", "source",
               "size_bytes", "created_at", "heartbeat_at")
           VALUES ($1, $2, $3, 'upload', 10, $4, $4)"#,
    )
    .bind(id)
    .bind(episode.0)
    .bind(env.member.0)
    .bind(long_ago)
    .execute(&env.pool)
    .await
    .unwrap();
    FailLostReceives::new(env.submissions.clone())
        .process(CronTick {
            run: 0,
            fired_at: SystemTime::now(),
        })
        .await
        .unwrap();
    let row = env.row(id).await;
    assert_eq!(row.state, SubmissionState::Failed);
    assert_eq!(row.failure, Some(Failure::ServerLost));
}

#[sqlx::test(migrations = "../../migrations")]
async fn another_members_grant_is_denied(pool: PgPool) {
    let env = env(pool).await;
    let other = member(&env.pool, "other", false).await;
    let (_, episode) = env.episode("Tenbin").await;
    let grant = env.granted(other, "theirs.mkv", FILE).await;
    let denied = env.submit(episode, grant).await;
    assert!(
        matches!(denied, Err(Error::Internal(base::Error::PermissionsDenied))),
        "{denied:?}"
    );
}
