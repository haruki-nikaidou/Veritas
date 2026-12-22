//! Metadata from a fake TMDB on a loopback port: linking a title by hand,
//! the matching job, covers, and what a member's progress leads to.

#![cfg(feature = "server")]
#![allow(clippy::unwrap_used)]

mod common;

use axum::extract::{Path, Query};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use bytes::Bytes;
use common::{Env, env, pg};
use kanau::processor::Processor;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;
use stream::entities::db::title::{MatchState, TitleId};
use stream::entities::db::title_source::Provider;
use stream::error::Error;
use stream::services::cover::{GetCover, RemoveCover, SetCover};
use stream::services::library::{CreateEpisode, CreateTitle, DeleteTitle, GetTitle};
use stream::services::metadata::automation::MatchPending;
use stream::services::metadata::settings::{GetMetadataApi, SetMetadataApi};
use stream::services::metadata::{
    Endpoints, LinkTitle, MetadataService, RequeueTitle, UnlinkTitle, http_client,
};
use stream::services::playback::{GetPlayback, ReportPosition};
use type_safe_data::encryption::Key256;

const TOKEN: &str = "tmdb-token";
const PNG: &[u8] = b"\x89PNG\r\n\x1A\n the poster";

fn authorized(headers: &HeaderMap) -> Result<(), StatusCode> {
    let expected = format!("Bearer {TOKEN}");
    match headers.get("authorization") {
        Some(value) if value.as_bytes() == expected.as_bytes() => Ok(()),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

async fn configuration(headers: HeaderMap) -> Result<Json<Value>, StatusCode> {
    authorized(&headers)?;
    Ok(Json(json!({})))
}

async fn search_shows(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    authorized(&headers)?;
    let results = match query["query"].as_str() {
        "Tenbin" => {
            json!([{"id": 1, "name": "Tenbin", "original_name": "天秤", "popularity": 2.0}])
        }
        "Twice" => json!([{"id": 1, "name": "Twice", "original_name": "Twice", "popularity": 2.0}]),
        "Long" => json!([{"id": 2, "name": "Long", "original_name": "Long", "popularity": 2.0}]),
        _ => json!([]),
    };
    Ok(Json(json!({ "results": results })))
}

async fn search_movies(
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, StatusCode> {
    authorized(&headers)?;
    let results = match query["query"].as_str() {
        "Tenbin" => json!([{"id": 9, "title": "Tenbin: The Movie", "popularity": 5.0}]),
        "Twice" => json!([{"id": 9, "title": "TWICE!", "popularity": 5.0}]),
        _ => json!([]),
    };
    Ok(Json(json!({ "results": results })))
}

async fn show(headers: HeaderMap, Path(id): Path<u32>) -> Result<Json<Value>, StatusCode> {
    authorized(&headers)?;
    match id {
        1 | 2 => Ok(Json(json!({
            "id": id,
            "name": "Tenbin",
            "original_name": "天秤",
            "overview": "The series.",
            "first_air_date": "2024-04-01",
            "poster_path": "/poster.png",
            "genres": [{"id": 1, "name": "Drama"}],
            "number_of_seasons": id,
        }))),
        _ => Err(StatusCode::NOT_FOUND),
    }
}

async fn season(
    headers: HeaderMap,
    Path((_, season)): Path<(u32, u32)>,
) -> Result<Json<Value>, StatusCode> {
    authorized(&headers)?;
    Ok(Json(json!({
        "season_number": season,
        "overview": "A pair of scales.",
        "air_date": "2024-04-07",
        "poster_path": null,
        "episodes": [
            {"episode_number": 1, "name": "The Balance"},
            {"episode_number": 2, "name": "The Weight"},
        ],
    })))
}

/// Serve the fake TMDB; where it is.
async fn serve_tmdb() -> Endpoints {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let router = Router::new()
        .route("/3/configuration", get(configuration))
        .route("/3/search/tv", get(search_shows))
        .route("/3/search/movie", get(search_movies))
        .route("/3/tv/{id}", get(show))
        .route("/3/tv/{id}/season/{season}", get(season))
        .route("/images/poster.png", get(|| async { PNG }));
    tokio::spawn(async move { axum::serve(listener, router).await });
    Endpoints {
        tmdb_api: format!("{base}/3"),
        tmdb_images: format!("{base}/images"),
        anidb_api: format!("{base}/none"),
        anidb_titles: format!("{base}/none"),
        anidb_images: format!("{base}/none"),
    }
}

async fn service(env: &Env) -> MetadataService {
    MetadataService::new(
        pg(&env.pool),
        env.redis.clone(),
        Some(Arc::new(Key256::from([7; 32]))),
        http_client().unwrap(),
        serve_tmdb().await,
        env.library.clone(),
    )
}

async fn set_token(env: &Env, metadata: &MetadataService, token: &str) -> Result<(), Error> {
    metadata
        .process(SetMetadataApi {
            guard: env.manage().await,
            anidb_client: String::new(),
            anidb_client_version: 1,
            tmdb_enabled: true,
            tmdb_token: Some(token.into()),
            language: "en".into(),
        })
        .await
        .map(|_| ())
}

async fn create(env: &Env, name: &str) -> TitleId {
    env.library
        .process(CreateTitle {
            guard: env.manage().await,
            name: name.into(),
        })
        .await
        .unwrap()
        .id
}

async fn state(env: &Env, id: TitleId) -> MatchState {
    env.library
        .process(GetTitle {
            guard: env.watch().await,
            id,
        })
        .await
        .unwrap()
        .title
        .match_state
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_link_fills_in_what_the_provider_knows(pool: PgPool) {
    let env = env(pool).await;
    let metadata = service(&env).await;
    let (title, _) = env.episode("Scales").await;
    let link = |reference: &'static str| {
        let (env, metadata) = (&env, &metadata);
        async move {
            metadata
                .process(LinkTitle {
                    guard: env.manage().await,
                    title,
                    provider: Provider::Tmdb,
                    reference: reference.into(),
                })
                .await
        }
    };
    assert!(matches!(
        link("tv/1/1").await,
        Err(Error::MetadataNotConfigured)
    ));
    set_token(&env, &metadata, TOKEN).await.unwrap();
    assert!(matches!(
        link("tv/404/1").await,
        Err(Error::Internal(base::Error::NotFound))
    ));
    assert!(matches!(
        link("person/1").await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
    assert_eq!(state(&env, title).await, MatchState::Pending);

    let linked = link("tv/1/1").await.unwrap();
    assert_eq!(linked.state, MatchState::Matched);
    let source = linked.source.unwrap();
    assert_eq!(source.reference, "tv/1/1");
    assert_eq!(source.suggested_category, "Series");
    assert_eq!(source.suggested_tags, ["Drama"]);
    assert_eq!(source.aliases, ["Tenbin", "天秤"]);

    let detail = env
        .library
        .process(GetTitle {
            guard: env.watch().await,
            id: title,
        })
        .await
        .unwrap();
    assert_eq!(detail.title.name, "Scales");
    assert_eq!(detail.title.original_name, "天秤");
    assert_eq!(detail.title.synopsis, "A pair of scales.");
    assert_eq!(detail.title.year, Some(2024));
    assert_eq!(detail.title.category, "");
    assert!(detail.title.tags.is_empty());
    assert_eq!(detail.episodes[0].episode.name, "The Balance");
    let cover = detail.title.cover_id.unwrap();
    assert!(env.holds(&format!("covers/{cover}")).await);
    let image = env
        .library
        .process(GetCover {
            guard: env.watch().await,
            cover,
        })
        .await
        .unwrap();
    assert_eq!(
        (image.content_type, image.data.as_ref()),
        ("image/png", PNG)
    );

    // An episode added later takes the provider's name, unless it has one.
    let second = env
        .library
        .process(CreateEpisode {
            guard: env.manage().await,
            title,
            number: 2,
            name: " ".into(),
        })
        .await
        .unwrap();
    assert_eq!(second.episode.name, "The Weight");

    // Linking again replaces the cover and leaves no old one behind.
    link("tv/1").await.unwrap();
    assert!(!env.holds(&format!("covers/{cover}")).await);

    let unlinked = metadata
        .process(UnlinkTitle {
            guard: env.manage().await,
            title,
        })
        .await
        .unwrap();
    assert_eq!(unlinked.state, MatchState::Manual);
    assert!(unlinked.source.is_none());
    let queued = metadata
        .process(RequeueTitle {
            guard: env.manage().await,
            title,
        })
        .await
        .unwrap();
    assert_eq!(queued.state, MatchState::Pending);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_token_tmdb_refuses_is_not_saved(pool: PgPool) {
    let env = env(pool).await;
    let metadata = service(&env).await;
    assert!(matches!(
        set_token(&env, &metadata, "wrong").await,
        Err(Error::Provider(text)) if !text.contains("127.0.0.1")
    ));
    let configured = || {
        let (env, metadata) = (&env, &metadata);
        async move {
            let guard = env.manage().await;
            let view = metadata.process(GetMetadataApi { guard }).await.unwrap();
            view.tmdb_configured
        }
    };
    assert!(!configured().await);
    // Nothing is stored that an empty token could keep.
    assert!(matches!(
        set_token(&env, &metadata, "").await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
    set_token(&env, &metadata, TOKEN).await.unwrap();
    set_token(&env, &metadata, "").await.unwrap();
    assert!(configured().await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_job_links_only_what_a_name_settles(pool: PgPool) {
    let env = env(pool).await;
    let metadata = service(&env).await;
    let settled = create(&env, "Tenbin").await;
    let twice = create(&env, "Twice").await;
    let long = create(&env, "Long").await;
    let unknown = create(&env, "Unknown").await;
    let run = || metadata.process(MatchPending { limit: 10 });
    assert_eq!(run().await.unwrap(), 0);
    for title in [settled, twice, long, unknown] {
        assert_eq!(state(&env, title).await, MatchState::Pending);
    }

    set_token(&env, &metadata, TOKEN).await.unwrap();
    assert_eq!(run().await.unwrap(), 1);
    assert_eq!(state(&env, settled).await, MatchState::Matched);
    // Two entries of the name; a series with two seasons; none.
    for title in [twice, long, unknown] {
        assert_eq!(state(&env, title).await, MatchState::Unmatched);
    }
    assert_eq!(run().await.unwrap(), 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_cover_is_an_image_and_goes_with_its_title(pool: PgPool) {
    let env = env(pool).await;
    let title = create(&env, "Tenbin").await;
    let set = |data: Bytes| {
        let env = &env;
        async move {
            env.library
                .process(SetCover {
                    guard: env.manage().await,
                    title,
                    data,
                })
                .await
        }
    };
    assert!(matches!(
        set(Bytes::from_static(b"plain text")).await,
        Err(Error::NotAnImage)
    ));
    let mut large = PNG.to_vec();
    large.resize(2 * 1024 * 1024 + 1, 0);
    assert!(matches!(
        set(Bytes::from(large)).await,
        Err(Error::TooLarge)
    ));
    let cover = set(Bytes::from_static(PNG))
        .await
        .unwrap()
        .cover_id
        .unwrap();
    assert!(env.holds(&format!("covers/{cover}")).await);
    let bare = env
        .library
        .process(RemoveCover {
            guard: env.manage().await,
            title,
        })
        .await
        .unwrap();
    assert_eq!(bare.cover_id, None);
    assert!(!env.holds(&format!("covers/{cover}")).await);

    let cover = set(Bytes::from_static(PNG))
        .await
        .unwrap()
        .cover_id
        .unwrap();
    env.library
        .process(DeleteTitle {
            guard: env.manage().await,
            id: title,
        })
        .await
        .unwrap();
    assert!(!env.holds(&format!("covers/{cover}")).await);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_position_is_kept_within_the_video(pool: PgPool) {
    let env = env(pool).await;
    let (title, episode) = env.episode("Tenbin").await;
    let report = |position_ms| {
        let env = &env;
        async move {
            env.playback
                .process(ReportPosition {
                    guard: env.watch().await,
                    episode,
                    position_ms,
                })
                .await
        }
    };
    assert!(matches!(report(1).await, Err(Error::NotReady)));
    sqlx::query(
        r#"INSERT INTO "stream"."submission" ("id", "episode_id", "source", "size_bytes",
               "state", "duration_ms", "ended_at")
           VALUES ($1, $2, 'upload', 10, 'ready', 600000, now())"#,
    )
    .bind(uuid::Uuid::now_v7())
    .bind(episode.0)
    .execute(&env.pool)
    .await
    .unwrap();
    // Where the player starts, and where the title page goes on.
    let resumes = || {
        let env = &env;
        async move {
            let playback = env
                .playback
                .process(GetPlayback {
                    guard: env.watch().await,
                    episode,
                })
                .await
                .unwrap();
            let detail = env
                .library
                .process(GetTitle {
                    guard: env.watch().await,
                    id: title,
                })
                .await
                .unwrap();
            let resume = detail.resume.map(|resume| resume.position_ms);
            (playback.resume_ms, resume)
        }
    };
    assert_eq!(resumes().await, (0, None));
    report(-5).await.unwrap();
    assert_eq!(resumes().await, (0, Some(0)));
    report(60_000).await.unwrap();
    assert_eq!(resumes().await, (60_000, Some(60_000)));
    report(9_999_999).await.unwrap();
    assert_eq!(resumes().await, (0, None));
}
