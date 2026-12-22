//! `SiteSettingsService`: the site's settings (`@base/site_metadata`) for
//! callers holding `membership.site.read` / `.write`.

use crate::permissions::{ReadSite, WriteSite};
use crate::services::access::{Allowed, Guard};
use crate::utils::text::{ValidDisplayName, ValidGroupDescription, ValidLocale};
use base::Error;
use base::config::{RegisterMode, SiteMetadataConfig, WebOrigin};
use base::services::config::{ConfigLoader, ConfigUpdater, LoadConfig, UpdateConfig};
use kanau::processor::Processor;
use rebac::Organization;
use wakuwaku::proof::Proven;

/// Reads and replaces the site's settings.
#[derive(Clone)]
pub struct SiteSettingsService {
    config: ConfigLoader,
    updater: ConfigUpdater,
}

impl SiteSettingsService {
    pub const fn new(config: ConfigLoader, updater: ConfigUpdater) -> Self {
        Self { config, updater }
    }
}

/// The site's settings.
pub struct GetSiteSettings {
    pub guard: Guard<Organization, Allowed<ReadSite, Organization>>,
}

/// Replace the settings of the site listed here; answers the written
/// settings. `app_origins` is not among them and stays as stored.
pub struct UpdateSiteSettings {
    pub guard: Guard<Organization, Allowed<WriteSite, Organization>>,
    pub site_name: Proven<String, ValidDisplayName>,
    pub site_description: Proven<String, ValidGroupDescription>,
    pub register_mode: RegisterMode,
    pub default_locale: Proven<String, ValidLocale>,
    pub web_origin: WebOrigin,
}

impl Processor<GetSiteSettings> for SiteSettingsService {
    type Output = SiteMetadataConfig;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetSiteSettings", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetSiteSettings) -> Result<SiteMetadataConfig, Error> {
        self.config
            .process(LoadConfig::<SiteMetadataConfig>::new())
            .await
    }
}

impl Processor<UpdateSiteSettings> for SiteSettingsService {
    type Output = SiteMetadataConfig;
    type Error = Error;

    #[tracing::instrument(name = "Service:UpdateSiteSettings", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: UpdateSiteSettings) -> Result<SiteMetadataConfig, Error> {
        let stored = self
            .config
            .process(LoadConfig::<SiteMetadataConfig>::new())
            .await?;
        let value = SiteMetadataConfig {
            site_name: input.site_name.subject().clone(),
            site_description: input.site_description.subject().clone(),
            site_register_mode: input.register_mode,
            default_locale: input.default_locale.subject().clone(),
            web_origin: input.web_origin,
            app_origins: stored.app_origins,
        };
        // The loader may read a replica, so answer what was written.
        self.updater
            .process(UpdateConfig {
                value: value.clone(),
                by: Some(input.guard.subject().caller.clone()),
            })
            .await?;
        Ok(value)
    }
}
