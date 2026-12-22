//! The metadata providers' settings.

use super::{MAX_ANSWER_BYTES, MetadataService};
use crate::entities::db::metadata_api::{
    FindMetadataApi, MetadataApiEntity, TMDB_TOKEN_ASSOCIATED_DATA, TmdbToken, TokenChange,
    UpsertMetadataApi,
};
use crate::error::Error;
use crate::services::subtitle::is_language_tag;
use crate::services::{ManageGuard, now_utc};
use kanau::processor::Processor;
use time::PrimitiveDateTime;

/// The longest name of an AniDB client.
const MAX_CLIENT_BYTES: usize = 32;
/// The highest version of an AniDB client.
const MAX_CLIENT_VERSION: u32 = 9999;
/// The longest TMDB token, in bytes.
const MAX_TOKEN_BYTES: usize = 4096;

/// The settings, as administrators see them: without TMDB's token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataApiView {
    /// Empty: AniDB is off.
    pub anidb_client: String,
    pub anidb_client_version: u32,
    /// UTC; when AniDB's title list was last loaded.
    pub anidb_titles_loaded_at: Option<PrimitiveDateTime>,
    pub tmdb_configured: bool,
    /// A BCP 47 tag.
    pub language: String,
}

impl From<Option<MetadataApiEntity>> for MetadataApiView {
    fn from(row: Option<MetadataApiEntity>) -> Self {
        match row {
            Some(row) => Self {
                anidb_client: row.anidb_client,
                anidb_client_version: u32::try_from(row.anidb_client_version).unwrap_or(1),
                anidb_titles_loaded_at: row.anidb_titles_loaded_at,
                tmdb_configured: row.tmdb_token_encrypted.is_some(),
                language: row.language,
            },
            None => Self {
                anidb_client: String::new(),
                anidb_client_version: 1,
                anidb_titles_loaded_at: None,
                tmdb_configured: false,
                language: "en".to_owned(),
            },
        }
    }
}

/// The settings.
pub struct GetMetadataApi {
    pub guard: ManageGuard,
}

impl Processor<GetMetadataApi> for MetadataService {
    type Output = MetadataApiView;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetMetadataApi", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetMetadataApi) -> Result<MetadataApiView, Error> {
        Ok(self.db.process(FindMetadataApi).await?.into())
    }
}

/// Save the settings. An empty `anidb_client` turns AniDB off; another
/// client than before may load the title list at once. With `tmdb_enabled`,
/// an empty or missing `tmdb_token` keeps the stored one, and a new one is
/// tried first: [`Error::Provider`] when TMDB refuses it, which saves
/// nothing. `InvalidInput` for a client that is not 1 to 32 letters and
/// digits, a version outside 1 to 9999, a malformed language, an overlong
/// token, or no token given and none stored.
pub struct SetMetadataApi {
    pub guard: ManageGuard,
    pub anidb_client: String,
    pub anidb_client_version: u32,
    pub tmdb_enabled: bool,
    pub tmdb_token: Option<String>,
    pub language: String,
}

impl Processor<SetMetadataApi> for MetadataService {
    type Output = MetadataApiView;
    type Error = Error;

    #[tracing::instrument(name = "Service:SetMetadataApi", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetMetadataApi) -> Result<MetadataApiView, Error> {
        let anidb_client = input.anidb_client.trim().to_owned();
        let language = input.language.trim().to_owned();
        if anidb_client.len() > MAX_CLIENT_BYTES
            || !anidb_client
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric())
            || !(1..=MAX_CLIENT_VERSION).contains(&input.anidb_client_version)
            || !is_language_tag(&language)
        {
            return Err(base::Error::InvalidInput.into());
        }
        let anidb_client_version =
            i32::try_from(input.anidb_client_version).map_err(|_| base::Error::InvalidInput)?;
        let stored = self.db.process(FindMetadataApi).await?;
        let given = input
            .tmdb_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty());
        let token = match (input.tmdb_enabled, given) {
            (false, _) => TokenChange::Clear,
            (true, Some(token)) if token.len() > MAX_TOKEN_BYTES => {
                return Err(base::Error::InvalidInput.into());
            }
            (true, Some(token)) => {
                let key = self.key()?;
                let request = self
                    .http
                    .get(format!("{}/configuration", self.endpoints.tmdb_api))
                    .bearer_auth(token);
                self.get_capped(request, MAX_ANSWER_BYTES).await?;
                TokenChange::Set(
                    TmdbToken::encrypt(key, token, TMDB_TOKEN_ASSOCIATED_DATA)
                        .map_err(|error| base::Error::Io(error.into()))?,
                )
            }
            (true, None) => {
                if !stored
                    .as_ref()
                    .is_some_and(|row| row.tmdb_token_encrypted.is_some())
                {
                    return Err(base::Error::InvalidInput.into());
                }
                TokenChange::Keep
            }
        };
        let row = self
            .db
            .process(UpsertMetadataApi {
                reset_anidb_titles: stored.is_some_and(|row| row.anidb_client != anidb_client),
                anidb_client,
                anidb_client_version,
                language,
                token,
                at: now_utc(),
            })
            .await?;
        Ok(Some(row).into())
    }
}
