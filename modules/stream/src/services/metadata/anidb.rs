//! AniDB. Its HTTP API answers one anime by ID, at most one request every 2
//! seconds, and has no search: names are looked up in the daily list of
//! every anime's titles, kept in `stream.anidb_title`.

use super::{
    Candidate, MAX_ANSWER_BYTES, MAX_CANDIDATES, MetadataService, ProviderMetadata, is_file_name,
    year_of,
};
use crate::entities::db::anidb_title::{
    AnidbTitleKind, AnidbTitleRow, DeleteStaleAnidbTitles, SearchAnidbTitles, UpsertAnidbTitles,
};
use crate::entities::db::metadata_api::{
    FindMetadataApi, MarkAnidbTitlesLoaded, MarkAnidbTitlesTried, MetadataApiEntity,
};
use crate::entities::db::title_source::{Provider, ProviderEpisode};
use crate::entities::redis::metadata::{
    ANIDB_ANIME, ANIDB_REQUESTS, ANIDB_REQUESTS_NAME, CachedAnime,
};
use crate::error::Error;
use crate::utils::metadata::{clean_anidb_text, normalize};
use anyhow::anyhow;
use kanau::processor::Processor;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::cmp::Reverse;
use std::io::{BufRead, BufReader, Read};
use time::{Duration, PrimitiveDateTime};
use url::Url;
use wakuwaku::entity::redis::collection::token_bucket_limiter::Admission;

/// The largest title list, as downloaded and unpacked.
const MAX_TITLES_BYTES: usize = 64 * 1024 * 1024;
const MAX_TITLES_XML_BYTES: u64 = 256 * 1024 * 1024;
/// Fewer titles than this are not the list.
const MIN_TITLES: usize = 1000;
/// How many titles one statement stores.
const TITLES_PER_STATEMENT: usize = 5000;
/// The time between two downloads of the title list, successful or not.
const TITLES_INTERVAL: Duration = Duration::hours(24);
/// How often a request waits for its turn before it gives up.
const MAX_WAITS: usize = 5;
/// The least weight of a tag that is suggested: 3 of AniDB's 6 stars.
const MIN_TAG_WEIGHT: u32 = 300;
/// The most tags suggested.
const MAX_SUGGESTED_TAGS: usize = 12;

/// Whether names can be looked up: AniDB is on and its title list loaded.
pub(super) const fn has_titles(api: &MetadataApiEntity) -> bool {
    !api.anidb_client.is_empty() && api.anidb_titles_loaded_at.is_some()
}

/// An XML element, once it ended: its attributes and the text directly in
/// it.
#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    text: String,
}

impl Element {
    fn open(start: &BytesStart<'_>) -> Result<Self, quick_xml::Error> {
        let mut attributes = Vec::new();
        for attribute in start.attributes() {
            let attribute = attribute?;
            attributes.push((
                attribute.key.as_ref().to_owned(),
                attribute
                    .normalized_value(XmlVersion::Implicit1_0)?
                    .into_owned(),
            ));
        }
        Ok(Self {
            name: start.name().as_ref().to_owned(),
            attributes,
            text: String::new(),
        })
    }

    /// The attribute `name`; empty without it.
    fn attribute(&self, name: &str) -> &str {
        self.attributes
            .iter()
            .find(|(key, _)| key == name)
            .map_or("", |(_, value)| value)
    }
}

fn unreadable(error: impl std::fmt::Display) -> Error {
    Error::Provider(format!("AniDB's answer cannot be read: {error}"))
}

/// Give `visit` every element of `xml` as it ends, with the elements it is
/// in, the root first.
fn each_element(
    xml: impl BufRead,
    mut visit: impl FnMut(&[Element], Element),
) -> Result<(), Error> {
    let mut reader = Reader::from_reader(xml);
    let mut open: Vec<Element> = Vec::new();
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        match reader.read_event_into(&mut buffer).map_err(unreadable)? {
            Event::Start(start) => open.push(Element::open(&start).map_err(unreadable)?),
            Event::Empty(start) => visit(&open, Element::open(&start).map_err(unreadable)?),
            Event::End(_) => {
                if let Some(ended) = open.pop() {
                    visit(&open, ended);
                }
            }
            Event::Text(text) => {
                if let Some(element) = open.last_mut() {
                    element.text.push_str(&text.xml10_content());
                }
            }
            Event::CData(text) => {
                if let Some(element) = open.last_mut() {
                    element.text.push_str(&text.xml10_content());
                }
            }
            Event::GeneralRef(entity) => {
                if let Some(element) = open.last_mut() {
                    match entity.resolve_char_ref().map_err(unreadable)? {
                        Some(character) => element.text.push(character),
                        None => element.text.push_str(
                            resolve_predefined_entity(&entity.xml10_content()).unwrap_or_default(),
                        ),
                    }
                }
            }
            Event::Eof if open.is_empty() => return Ok(()),
            Event::Eof => return Err(unreadable("it ends early")),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
}

/// A `<title>` in an anime or an episode.
struct Title {
    kind: String,
    language: String,
    text: String,
}

impl From<Element> for Title {
    fn from(element: Element) -> Self {
        Self {
            kind: element.attribute("type").to_owned(),
            language: element.attribute("xml:lang").to_owned(),
            text: element.text.trim().to_owned(),
        }
    }
}

/// The text of the first title in the first of `languages` that has one.
fn title_in(titles: &[Title], languages: &[&str]) -> Option<String> {
    languages
        .iter()
        .find_map(|language| {
            titles
                .iter()
                .find(|title| title.language.eq_ignore_ascii_case(language))
        })
        .map(|title| title.text.clone())
}

/// The primary subtag of a language tag: `en` of `en-US`.
fn primary(language: &str) -> &str {
    language
        .split_once('-')
        .map_or(language, |(primary, _)| primary)
}

/// AniDB's answer about anime `aid`, with names in `language` where it has
/// them and the picture at `images`. `NotFound` when it says there is none,
/// [`Error::Provider`] for any other error it answers.
fn parse_anime(
    xml: &str,
    aid: u32,
    language: &str,
    images: &str,
) -> Result<ProviderMetadata, Error> {
    let mut failure = None;
    let mut titles: Vec<Title> = Vec::new();
    let (mut start_date, mut description, mut picture) =
        (String::new(), String::new(), String::new());
    let mut tags: Vec<(u32, String)> = Vec::new();
    let mut tag_name = String::new();
    let mut episodes = Vec::new();
    let mut episode_number = None;
    let mut episode_titles: Vec<Title> = Vec::new();
    let mut is_anime = false;
    let languages = [language, primary(language)];
    each_element(xml.as_bytes(), |parents, element| {
        let parent = parents.last().map_or("", |parent| parent.name.as_str());
        match (parents.len(), parent, element.name.as_str()) {
            (0, _, "error") => failure = Some(element.text.trim().to_owned()),
            (0, _, "anime") => is_anime = true,
            (1, _, "startdate") => start_date = element.text,
            (1, _, "description") => description = element.text,
            (1, _, "picture") => picture = element.text.trim().to_owned(),
            (2, "titles", "title") => titles.push(element.into()),
            (3, "tag", "name") => tag_name = element.text.trim().to_owned(),
            (2, "tags", "tag") => {
                let name = std::mem::take(&mut tag_name);
                let weight = element.attribute("weight").parse().unwrap_or(0);
                if weight >= MIN_TAG_WEIGHT {
                    tags.push((weight, name));
                }
            }
            (3, "episode", "epno") if element.attribute("type") == "1" => {
                episode_number = element.text.trim().parse().ok();
            }
            (3, "episode", "title") => episode_titles.push(element.into()),
            (2, "episodes", "episode") => {
                let titles = std::mem::take(&mut episode_titles);
                let name = title_in(&titles, &[languages[0], languages[1], "en", "x-jat"])
                    .or_else(|| titles.into_iter().next().map(|title| title.text));
                if let Some((number, name)) = episode_number.take().zip(name) {
                    episodes.push(ProviderEpisode { number, name });
                }
            }
            _ => {}
        }
    })?;
    if let Some(failure) = failure {
        return Err(if failure.to_ascii_lowercase().contains("not found") {
            base::Error::NotFound.into()
        } else {
            Error::Provider(format!("AniDB says: {failure}"))
        });
    }
    if !is_anime {
        return Err(unreadable("it is not about an anime"));
    }
    let main = titles
        .iter()
        .find(|title| title.kind == "main")
        .map(|title| title.text.clone())
        .unwrap_or_default();
    titles.retain(|title| title.kind == "official");
    let mut aliases = vec![main.clone()];
    aliases.extend(
        titles
            .iter()
            .filter(|title| {
                ["x-jat", "ja", "en", languages[0], languages[1]]
                    .iter()
                    .any(|language| title.language.eq_ignore_ascii_case(language))
            })
            .map(|title| title.text.clone()),
    );
    tags.sort_by_key(|(weight, _)| Reverse(*weight));
    Ok(ProviderMetadata {
        provider: Provider::Anidb,
        reference: aid.to_string(),
        name: title_in(&titles, &languages).unwrap_or_else(|| main.clone()),
        original_name: title_in(&titles, &["ja"]).unwrap_or(main),
        synopsis: clean_anidb_text(&description),
        year: year_of(&start_date),
        aliases,
        suggested_category: "Anime".to_owned(),
        suggested_tags: tags
            .into_iter()
            .take(MAX_SUGGESTED_TAGS)
            .map(|(_, name)| name)
            .collect(),
        episodes,
        cover_url: is_file_name(&picture)
            .then(|| Url::parse(&format!("{images}/{picture}")).ok())
            .flatten(),
    }
    .bounded())
}

/// The titles in AniDB's list: main, official and other names, without
/// abbreviations and without those that have no letter or digit.
fn parse_titles(xml: impl BufRead) -> Result<Vec<AnidbTitleRow>, Error> {
    let mut rows = Vec::new();
    each_element(xml, |parents, element| {
        let Some(anime) = parents.last().filter(|parent| parent.name == "anime") else {
            return;
        };
        if element.name != "title" {
            return;
        }
        let kind = match element.attribute("type") {
            "main" => AnidbTitleKind::Main,
            "official" => AnidbTitleKind::Official,
            // `kana` is a Japanese title as it is read.
            "syn" | "synonym" | "kana" => AnidbTitleKind::Synonym,
            _ => return,
        };
        let Ok(aid) = anime.attribute("aid").parse() else {
            return;
        };
        let title = element.text.trim();
        let normalized = normalize(title);
        if !normalized.is_empty() {
            rows.push(AnidbTitleRow {
                aid,
                kind,
                language: element.attribute("xml:lang").to_owned(),
                title: title.to_owned(),
                normalized,
            });
        }
    })?;
    Ok(rows)
}

impl MetadataService {
    /// The anime with a title containing `query`.
    pub(super) async fn search_anidb(
        &self,
        api: &MetadataApiEntity,
        query: &str,
    ) -> Result<Vec<Candidate>, Error> {
        if !has_titles(api) {
            return Err(Error::MetadataNotConfigured);
        }
        let normalized = normalize(query);
        if normalized.is_empty() {
            return Err(base::Error::InvalidInput.into());
        }
        let hits = self
            .db
            .process(SearchAnidbTitles {
                normalized,
                limit: i64::try_from(MAX_CANDIDATES).unwrap_or(i64::MAX),
            })
            .await?;
        Ok(hits
            .into_iter()
            .map(|hit| Candidate {
                provider: Provider::Anidb,
                reference: hit.aid.to_string(),
                name: hit.name,
                original_name: hit.matched,
                year: None,
                kind: "anime",
            })
            .collect())
    }

    /// Anime `aid`, asked at most once a day.
    #[tracing::instrument(name = "HTTP:AniDB.anime", skip_all, err, fields(aid = aid))]
    pub(super) async fn anime(
        &self,
        api: &MetadataApiEntity,
        aid: u32,
    ) -> Result<ProviderMetadata, Error> {
        if api.anidb_client.is_empty() {
            return Err(Error::MetadataNotConfigured);
        }
        let images = &self.endpoints.anidb_images;
        let key = aid.to_be_bytes();
        if let Some(cached) = self.redis.process(ANIDB_ANIME.get(key.as_slice())).await? {
            return parse_anime(&cached.xml, aid, &api.language, images);
        }
        self.wait_for_anidb().await?;
        let request = self.http.get(&self.endpoints.anidb_api).query(&[
            ("request", "anime"),
            ("client", api.anidb_client.as_str()),
            ("clientver", api.anidb_client_version.to_string().as_str()),
            ("protover", "1"),
            ("aid", aid.to_string().as_str()),
        ]);
        let answer = self.get_capped(request, MAX_ANSWER_BYTES).await?;
        let xml = String::from_utf8_lossy(&answer).into_owned();
        let metadata = parse_anime(&xml, aid, &api.language, images)?;
        self.redis
            .process(ANIDB_ANIME.put(key.as_slice(), CachedAnime { xml }))
            .await?;
        Ok(metadata)
    }

    /// Wait for the turn to ask AniDB; [`Error::Provider`] when others keep
    /// taking it.
    async fn wait_for_anidb(&self) -> Result<(), Error> {
        for _ in 0..MAX_WAITS {
            let admission = self
                .redis
                .process(ANIDB_REQUESTS.acquire(ANIDB_REQUESTS_NAME, 1))
                .await?;
            match admission {
                Admission::Allowed { .. } => return Ok(()),
                Admission::Denied { retry_after } => {
                    // Always known: one request never costs more than the bucket holds.
                    tokio::time::sleep(retry_after.unwrap_or_default()).await;
                }
            }
        }
        Err(Error::Provider("AniDB is busy".to_owned()))
    }
}

/// Load AniDB's title list, unless AniDB is off or a load was tried in the
/// 24 hours before `now`. Not guarded: for the cron job.
pub struct RefreshAnidbTitles {
    /// UTC.
    pub now: PrimitiveDateTime,
}

impl Processor<RefreshAnidbTitles> for MetadataService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:RefreshAnidbTitles", skip_all, err)]
    async fn process(&self, input: RefreshAnidbTitles) -> Result<(), Error> {
        let Some(api) = self.db.process(FindMetadataApi).await? else {
            return Ok(());
        };
        let tried = api
            .anidb_titles_tried_at
            .is_some_and(|tried| tried.saturating_add(TITLES_INTERVAL) > input.now);
        if api.anidb_client.is_empty() || tried {
            return Ok(());
        }
        // First, so a failure is not tried again before a day is over:
        // AniDB bans who asks more often.
        self.db
            .process(MarkAnidbTitlesTried { at: input.now })
            .await?;
        let packed = self
            .get_capped(
                self.http.get(&self.endpoints.anidb_titles),
                MAX_TITLES_BYTES,
            )
            .await?;
        let mut rows = tokio::task::spawn_blocking(move || {
            let xml = flate2::read::GzDecoder::new(packed.as_ref()).take(MAX_TITLES_XML_BYTES);
            let mut rows = parse_titles(BufReader::new(xml))?;
            // One statement may not touch a key twice.
            rows.sort_unstable();
            rows.dedup_by(|a, b| {
                (a.aid, a.kind, &a.language, &a.title) == (b.aid, b.kind, &b.language, &b.title)
            });
            Ok::<_, Error>(rows)
        })
        .await
        .map_err(|error| base::Error::Io(anyhow!("reading AniDB's titles stopped: {error}")))??;
        if rows.len() < MIN_TITLES {
            return Err(Error::Provider(
                "the AniDB title list is implausibly short".to_owned(),
            ));
        }
        let count = rows.len();
        while !rows.is_empty() {
            let rest = rows.split_off(rows.len().min(TITLES_PER_STATEMENT));
            let rows = std::mem::replace(&mut rows, rest);
            self.db
                .process(UpsertAnidbTitles {
                    rows,
                    at: input.now,
                })
                .await?;
        }
        self.db
            .process(DeleteStaleAnidbTitles { before: input.now })
            .await?;
        self.db
            .process(MarkAnidbTitlesLoaded { at: input.now })
            .await?;
        tracing::info!(titles = count, "loaded AniDB's title list");
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const ANIME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<anime id="17617" restricted="false">
  <type>TV Series</type>
  <startdate>2023-09-29</startdate>
  <titles>
    <title xml:lang="x-jat" type="main">Sousou no Frieren</title>
    <title xml:lang="ja" type="official">葬送のフリーレン</title>
    <title xml:lang="en" type="official">Frieren: Beyond Journey&apos;s End</title>
    <title xml:lang="fr" type="official">Frieren &amp; Co</title>
    <title xml:lang="ko" type="official">장송의 프리렌</title>
    <title xml:lang="en" type="short">Frieren</title>
  </titles>
  <relatedanime><anime id="1" type="Sequel">Other</anime></relatedanime>
  <description>http://anidb.net/ch1 [Frieren] is an elf &#233; mage.</description>
  <picture>290301.jpg</picture>
  <tags>
    <tag id="1" weight="300"><name>fantasy</name><description>x</description></tag>
    <tag id="2" weight="600"><name>elf</name></tag>
    <tag id="3" weight="299"><name>weak</name></tag>
  </tags>
  <characters><character id="9"><name>Himmel</name><picture>999.jpg</picture></character></characters>
  <episodes>
    <episode id="1"><epno type="1">1</epno><title xml:lang="ja">冒険の終わり</title><title xml:lang="en">The Journey&#x27;s End</title></episode>
    <episode id="2"><epno type="1">2</epno><title xml:lang="ja">別に魔法じゃなくたって…</title></episode>
    <episode id="3"><epno type="2">S1</epno><title xml:lang="en">Special</title></episode>
    <episode id="4"><epno type="3">C1</epno><title xml:lang="en">Opening</title></episode>
  </episodes>
</anime>"#;

    #[test]
    fn an_anime_is_read_in_the_language_asked() {
        let entry = parse_anime(ANIME, 17617, "fr-CA", "https://images.test").unwrap();
        assert_eq!(entry.reference, "17617");
        assert_eq!(entry.name, "Frieren & Co");
        assert_eq!(entry.original_name, "葬送のフリーレン");
        assert_eq!(entry.synopsis, "Frieren is an elf é mage.");
        assert_eq!(entry.year, Some(2023));
        assert_eq!(
            entry.aliases,
            [
                "Sousou no Frieren",
                "葬送のフリーレン",
                "Frieren: Beyond Journey's End",
                "Frieren & Co"
            ]
        );
        assert_eq!(entry.suggested_category, "Anime");
        assert_eq!(entry.suggested_tags, ["elf", "fantasy"]);
        let episodes: Vec<_> = entry
            .episodes
            .iter()
            .map(|episode| (episode.number, episode.name.as_str()))
            .collect();
        assert_eq!(
            episodes,
            [(1, "The Journey's End"), (2, "別に魔法じゃなくたって…")]
        );
        assert_eq!(
            entry.cover_url.unwrap().as_str(),
            "https://images.test/290301.jpg"
        );
        let other = parse_anime(ANIME, 17617, "it", "https://images.test").unwrap();
        assert_eq!(other.name, "Sousou no Frieren");
    }

    #[test]
    fn an_error_is_no_anime() {
        let parse = |xml: &str| parse_anime(xml, 1, "en", "https://images.test");
        assert!(matches!(
            parse(r#"<error code="302">client version missing or invalid</error>"#),
            Err(Error::Provider(text)) if text.contains("client version")
        ));
        assert!(matches!(
            parse("<error>Anime not found</error>"),
            Err(Error::Internal(base::Error::NotFound))
        ));
        for unreadable in ["", "<html><body>Banned</body></html>", "<anime><titles>"] {
            assert!(
                matches!(parse(unreadable), Err(Error::Provider(_))),
                "{unreadable:?}"
            );
        }
    }

    #[test]
    fn a_picture_that_is_a_path_is_ignored() {
        let xml = "<anime><picture>../x.jpg</picture></anime>";
        let entry = parse_anime(xml, 1, "en", "https://images.test").unwrap();
        assert_eq!(entry.cover_url, None);
    }

    #[test]
    fn the_title_list_is_read_without_abbreviations() {
        let xml = r#"<?xml version="1.0"?>
<animetitles>
  <anime aid="1">
    <title type="short" xml:lang="en">CotS</title>
    <title xml:lang="x-jat" type="main">Seikai no Monshou</title>
    <title xml:lang="en" type="official">Crest &amp; Stars</title>
    <title xml:lang="cs" type="syn">Hvězdný erb</title>
    <title xml:lang="ja" type="kana">せいかい</title>
    <title xml:lang="ja" type="syn">!!</title>
  </anime>
</animetitles>"#;
        let rows: Vec<_> = parse_titles(xml.as_bytes())
            .unwrap()
            .into_iter()
            .map(|row| (row.aid, row.kind, row.language, row.title, row.normalized))
            .collect();
        let row = |kind, language: &str, title: &str, normalized: &str| {
            (
                1,
                kind,
                language.to_owned(),
                title.to_owned(),
                normalized.to_owned(),
            )
        };
        assert_eq!(
            rows,
            [
                row(
                    AnidbTitleKind::Main,
                    "x-jat",
                    "Seikai no Monshou",
                    "seikainomonshou"
                ),
                row(
                    AnidbTitleKind::Official,
                    "en",
                    "Crest & Stars",
                    "creststars"
                ),
                row(AnidbTitleKind::Synonym, "cs", "Hvězdný erb", "hvězdnýerb"),
                row(AnidbTitleKind::Synonym, "ja", "せいかい", "せいかい"),
            ]
        );
    }
}
