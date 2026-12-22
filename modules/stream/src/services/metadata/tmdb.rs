//! TMDB: films, and series by season.

use super::{
    Candidate, MAX_ANSWER_BYTES, MAX_CANDIDATES, MetadataService, ProviderMetadata, Reference,
    is_file_name, year_of,
};
use crate::entities::db::title_source::{Provider, ProviderEpisode};
use crate::error::Error;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;
use zeroize::Zeroizing;

/// TMDB as the settings reach it.
pub(super) struct Tmdb<'a> {
    pub(super) service: &'a MetadataService,
    /// The API read access token.
    pub(super) token: Zeroizing<String>,
    pub(super) language: &'a str,
}

#[derive(Debug, Deserialize)]
struct Found<T> {
    results: Vec<T>,
}

#[derive(Debug, Deserialize)]
struct FoundShow {
    id: u32,
    name: Option<String>,
    original_name: Option<String>,
    first_air_date: Option<String>,
    #[serde(default)]
    popularity: f64,
}

#[derive(Debug, Deserialize)]
struct FoundMovie {
    id: u32,
    title: Option<String>,
    original_title: Option<String>,
    release_date: Option<String>,
    #[serde(default)]
    popularity: f64,
}

#[derive(Debug, Deserialize)]
struct Genre {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Movie {
    id: u32,
    title: Option<String>,
    original_title: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    poster_path: Option<String>,
    #[serde(default)]
    genres: Vec<Genre>,
}

/// A series, before one of its seasons is chosen.
#[derive(Debug, Deserialize)]
pub(super) struct Show {
    id: u32,
    name: Option<String>,
    original_name: Option<String>,
    overview: Option<String>,
    first_air_date: Option<String>,
    poster_path: Option<String>,
    #[serde(default)]
    genres: Vec<Genre>,
    /// Without its specials.
    #[serde(default)]
    pub(super) number_of_seasons: u32,
}

#[derive(Debug, Deserialize)]
struct Season {
    season_number: u32,
    overview: Option<String>,
    air_date: Option<String>,
    poster_path: Option<String>,
    #[serde(default)]
    episodes: Vec<Episode>,
}

#[derive(Debug, Deserialize)]
struct Episode {
    episode_number: u32,
    name: Option<String>,
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

/// The shows and films found, the most popular first.
fn candidates(shows: Vec<FoundShow>, movies: Vec<FoundMovie>) -> Vec<Candidate> {
    let shows = shows.into_iter().map(|show| {
        let candidate = Candidate {
            provider: Provider::Tmdb,
            reference: format!("tv/{}", show.id),
            name: show.name.unwrap_or_default(),
            original_name: show.original_name.unwrap_or_default(),
            year: show.first_air_date.as_deref().and_then(year_of),
            kind: "tv",
        };
        (show.popularity, candidate)
    });
    let movies = movies.into_iter().map(|movie| {
        let candidate = Candidate {
            provider: Provider::Tmdb,
            reference: format!("movie/{}", movie.id),
            name: movie.title.unwrap_or_default(),
            original_name: movie.original_title.unwrap_or_default(),
            year: movie.release_date.as_deref().and_then(year_of),
            kind: "movie",
        };
        (movie.popularity, candidate)
    });
    let mut all: Vec<_> = shows.chain(movies).collect();
    all.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    all.into_iter()
        .take(MAX_CANDIDATES)
        .map(|(_, candidate)| candidate)
        .collect()
}

/// The address of `poster`, a path such as `/abc.jpg`, at `images`.
fn poster_url(poster: Option<&str>, images: &str) -> Option<Url> {
    let file = poster?.strip_prefix('/')?;
    is_file_name(file)
        .then(|| Url::parse(&format!("{images}/{file}")).ok())
        .flatten()
}

fn movie_metadata(movie: Movie, images: &str) -> ProviderMetadata {
    let name = movie.title.unwrap_or_default();
    let original_name = movie.original_title.unwrap_or_default();
    ProviderMetadata {
        provider: Provider::Tmdb,
        reference: Reference::Movie(movie.id).to_string(),
        aliases: vec![name.clone(), original_name.clone()],
        name,
        original_name,
        synopsis: movie.overview.unwrap_or_default(),
        year: movie.release_date.as_deref().and_then(year_of),
        suggested_category: "Film".to_owned(),
        suggested_tags: movie.genres.into_iter().map(|genre| genre.name).collect(),
        episodes: Vec::new(),
        cover_url: poster_url(movie.poster_path.as_deref(), images),
    }
    .bounded()
}

fn season_metadata(show: Show, season: Season, images: &str) -> ProviderMetadata {
    let name = show.name.unwrap_or_default();
    let original_name = show.original_name.unwrap_or_default();
    let reference = Reference::Season {
        show: show.id,
        season: season.season_number,
    };
    ProviderMetadata {
        provider: Provider::Tmdb,
        reference: reference.to_string(),
        aliases: vec![name.clone(), original_name.clone()],
        name,
        original_name,
        synopsis: filled(season.overview)
            .or(show.overview)
            .unwrap_or_default(),
        year: season
            .air_date
            .as_deref()
            .and_then(year_of)
            .or_else(|| show.first_air_date.as_deref().and_then(year_of)),
        suggested_category: "Series".to_owned(),
        suggested_tags: show.genres.into_iter().map(|genre| genre.name).collect(),
        episodes: season
            .episodes
            .into_iter()
            .map(|episode| ProviderEpisode {
                number: episode.episode_number,
                name: episode.name.unwrap_or_default(),
            })
            .collect(),
        cover_url: poster_url(season.poster_path.as_deref(), images)
            .or_else(|| poster_url(show.poster_path.as_deref(), images)),
    }
    .bounded()
}

impl Tmdb<'_> {
    /// What TMDB answers `path` with.
    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, Error> {
        let request = self
            .service
            .http
            .get(format!("{}/{path}", self.service.endpoints.tmdb_api))
            .query(&[("language", self.language)])
            .query(query)
            .bearer_auth(self.token.as_str());
        let answer = self.service.get_capped(request, MAX_ANSWER_BYTES).await?;
        serde_json::from_slice(&answer)
            .map_err(|error| Error::Provider(format!("TMDB's answer cannot be read: {error}")))
    }

    /// The series and films named like `query`.
    #[tracing::instrument(name = "HTTP:TMDB.search", skip_all, err)]
    pub(super) async fn search(&self, query: &str) -> Result<Vec<Candidate>, Error> {
        let query = [("query", query), ("include_adult", "false"), ("page", "1")];
        let (shows, movies) = tokio::try_join!(
            self.get::<Found<FoundShow>>("search/tv", &query),
            self.get::<Found<FoundMovie>>("search/movie", &query),
        )?;
        Ok(candidates(shows.results, movies.results))
    }

    /// Film `id`.
    #[tracing::instrument(name = "HTTP:TMDB.movie", skip_all, err)]
    pub(super) async fn movie(&self, id: u32) -> Result<ProviderMetadata, Error> {
        let movie = self.get(&format!("movie/{id}"), &[]).await?;
        Ok(movie_metadata(movie, &self.service.endpoints.tmdb_images))
    }

    /// Series `id`.
    #[tracing::instrument(name = "HTTP:TMDB.show", skip_all, err)]
    pub(super) async fn show(&self, id: u32) -> Result<Show, Error> {
        self.get(&format!("tv/{id}"), &[]).await
    }

    /// Season `season` of `show`.
    #[tracing::instrument(name = "HTTP:TMDB.season", skip_all, err)]
    pub(super) async fn season(&self, show: Show, season: u32) -> Result<ProviderMetadata, Error> {
        let season = self
            .get(&format!("tv/{}/season/{season}", show.id), &[])
            .await?;
        Ok(season_metadata(
            show,
            season,
            &self.service.endpoints.tmdb_images,
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const IMAGES: &str = "https://images.test";

    #[test]
    fn candidates_are_merged_by_popularity() {
        let shows: Found<FoundShow> = serde_json::from_str(
            r#"{"page":1,"results":[
                {"id":1,"name":"Tenbin","original_name":"天秤","first_air_date":"2024-04-01","popularity":5.5},
                {"id":2,"name":"Unaired","original_name":null,"first_air_date":"","popularity":0.1}
            ]}"#,
        )
        .unwrap();
        let movies: Found<FoundMovie> = serde_json::from_str(
            r#"{"results":[{"id":1,"title":"Tenbin: The Movie","original_title":"劇場版","release_date":"2025-01-02","popularity":9}]}"#,
        )
        .unwrap();
        let found = candidates(shows.results, movies.results);
        let listed: Vec<_> = found
            .iter()
            .map(|found| {
                (
                    found.reference.as_str(),
                    found.name.as_str(),
                    found.original_name.as_str(),
                    found.year,
                    found.kind,
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                (
                    "movie/1",
                    "Tenbin: The Movie",
                    "劇場版",
                    Some(2025),
                    "movie"
                ),
                ("tv/1", "Tenbin", "天秤", Some(2024), "tv"),
                ("tv/2", "Unaired", "", None, "tv"),
            ]
        );
    }

    #[test]
    fn a_film_is_read() {
        let movie = serde_json::from_str(
            r#"{"id":603,"title":"The Matrix","original_title":"The Matrix","overview":"A hacker.",
                "release_date":"1999-03-31","poster_path":"/p.jpg","genres":[{"id":28,"name":"Action"}]}"#,
        )
        .unwrap();
        let entry = movie_metadata(movie, IMAGES);
        assert_eq!(entry.reference, "movie/603");
        assert_eq!(entry.aliases, ["The Matrix"]);
        assert_eq!(entry.year, Some(1999));
        assert_eq!(entry.suggested_category, "Film");
        assert_eq!(entry.suggested_tags, ["Action"]);
        assert_eq!(
            entry.cover_url.unwrap().as_str(),
            "https://images.test/p.jpg"
        );
    }

    #[test]
    fn a_season_falls_back_to_its_series() {
        let show = || {
            serde_json::from_str::<Show>(
                r#"{"id":7,"name":"Tenbin","original_name":"天秤","overview":"The series.",
                    "first_air_date":"2020-01-01","poster_path":"/show.jpg","genres":[],"number_of_seasons":2}"#,
            )
            .unwrap()
        };
        let full = serde_json::from_str(
            r#"{"season_number":2,"overview":"The second.","air_date":"2022-01-01","poster_path":"/two.jpg",
                "episodes":[{"episode_number":1,"name":"One"},{"episode_number":2,"name":null}]}"#,
        )
        .unwrap();
        let entry = season_metadata(show(), full, IMAGES);
        assert_eq!(entry.reference, "tv/7/2");
        assert_eq!(entry.name, "Tenbin");
        assert_eq!(entry.synopsis, "The second.");
        assert_eq!(entry.year, Some(2022));
        assert_eq!(
            entry.episodes,
            [ProviderEpisode {
                number: 1,
                name: "One".to_owned()
            }]
        );
        assert_eq!(
            entry.cover_url.unwrap().as_str(),
            "https://images.test/two.jpg"
        );

        let bare = serde_json::from_str(
            r#"{"season_number":1,"overview":"","air_date":null,"poster_path":null,"episodes":[]}"#,
        )
        .unwrap();
        let entry = season_metadata(show(), bare, IMAGES);
        assert_eq!(entry.synopsis, "The series.");
        assert_eq!(entry.year, Some(2020));
        assert_eq!(
            entry.cover_url.unwrap().as_str(),
            "https://images.test/show.jpg"
        );
    }

    #[test]
    fn a_poster_that_is_no_file_name_is_ignored() {
        for poster in ["x.jpg", "/../x.jpg", "//evil.test/x.jpg", "/x.jpg?y", "/"] {
            assert_eq!(poster_url(Some(poster), IMAGES), None, "{poster:?}");
        }
    }
}
