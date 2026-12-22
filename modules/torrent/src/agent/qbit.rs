//! qBittorrent's Web API, as the three things the agent asks of it: the
//! changes since the last poll, its version, and one [`Command`].

use super::preferences;
use super::sync::SyncData;
use crate::model::{
    AddOptions, Command, CommandOutcome, FilePriority, InfoHash, ManageAction, ManageKind, Peer,
    QbPreferences, QueueMove, TorrentDetail, TorrentFile, TorrentProperties, TorrentSource,
    Tracker,
};
use kanau::processor::Processor;
use qbit_rs::Qbit;
use qbit_rs::model as qb;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

/// A qBittorrent that does not answer a request made here within this is
/// unreachable.
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);

/// Ask qBittorrent what changed since the answer numbered `rid`; 0 asks for
/// everything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Poll {
    pub rid: i64,
}

/// Ask qBittorrent for its version, e.g. `v5.1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version;

/// Why a request to qBittorrent made around qbit-rs failed.
#[derive(Debug, thiserror::Error)]
pub enum PollError {
    #[error("the qBittorrent URL cannot carry a path")]
    Url(#[from] url::ParseError),
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

/// The qBittorrent this agent runs beside.
#[derive(Clone)]
pub struct QbitClient {
    qbit: Arc<Qbit>,
    /// Polls go around qbit-rs, which refuses answers it does not know
    /// every part of. It keeps cookies: qBittorrent remembers what it told
    /// a session, and without one every answer is a full one.
    http: reqwest::Client,
    /// Ends with `/`.
    base: Url,
}

impl QbitClient {
    /// Does not connect until used. qBittorrent must bypass authentication
    /// for clients on localhost: it then gives any request a session, and
    /// answers a login without a name with a session cookie, which qbit-rs
    /// keeps.
    pub fn new(url: &Url) -> Result<Self, reqwest::Error> {
        let mut base = url.clone();
        if !base.path().ends_with('/') {
            base.set_path(&format!("{}/", base.path()));
        }
        Ok(Self {
            qbit: Arc::new(Qbit::new(url.clone(), qb::Credential::new("", ""))),
            http: reqwest::Client::builder().cookie_store(true).build()?,
            base,
        })
    }
}

impl Processor<Poll> for QbitClient {
    type Output = SyncData;
    type Error = PollError;

    // No span: this runs at every poll, for as long as the agent does.
    async fn process(&self, Poll { rid }: Poll) -> Result<SyncData, PollError> {
        let mut url = self.base.join("api/v2/sync/maindata")?;
        url.set_query(Some(&format!("rid={rid}")));
        let response = self.http.get(url).timeout(HTTP_TIMEOUT).send().await?;
        Ok(response.error_for_status()?.json().await?)
    }
}

impl Processor<Version> for QbitClient {
    type Output = String;
    type Error = qbit_rs::Error;

    // No span: a part of a poll.
    async fn process(&self, Version: Version) -> Result<String, qbit_rs::Error> {
        self.qbit.get_version().await
    }
}

impl Processor<Command> for QbitClient {
    type Output = CommandOutcome;
    type Error = Infallible;

    /// Never fails: what goes wrong is the outcome, in qBittorrent's words.
    #[tracing::instrument(name = "HTTP:QbitClient.Command", skip_all)]
    async fn process(&self, command: Command) -> Result<CommandOutcome, Infallible> {
        Ok(self
            .execute(command)
            .await
            .unwrap_or_else(|refused| CommandOutcome::Error(refused.to_string())))
    }
}

/// Why a command was not carried out.
#[derive(Debug, thiserror::Error)]
enum Refused {
    #[error(transparent)]
    Qbittorrent(#[from] qbit_rs::Error),
    #[error(transparent)]
    Http(#[from] PollError),
    /// The command cannot be put to qBittorrent. The server checks commands
    /// before it sends them, so this is a server of another version.
    #[error("{0}")]
    Invalid(&'static str),
}

impl QbitClient {
    async fn execute(&self, command: Command) -> Result<CommandOutcome, Refused> {
        match command {
            Command::Add { source, options } => self.add(source, options).await?,
            Command::Manage(action) => self.manage(action).await?,
            Command::GetDetail(hash) => {
                return Ok(CommandOutcome::Detail(self.detail(&hash).await?));
            }
            Command::GetPeers(hash) => return Ok(CommandOutcome::Peers(self.peers(&hash).await?)),
            Command::GetPreferences => {
                return Ok(CommandOutcome::Preferences(self.preferences().await?));
            }
            Command::SetPreferences(change) => self.set_preferences(change).await?,
            // The uplink hands copies to the agent's own worker.
            Command::Copy(_) => return Err(Refused::Invalid("copy is not a qBittorrent command")),
        }
        Ok(CommandOutcome::Done)
    }

    async fn add(&self, source: TorrentSource, options: AddOptions) -> Result<(), Refused> {
        let source = match source {
            TorrentSource::Url(url) => qb::TorrentSource::Urls {
                urls: vec![Url::parse(&url).map_err(|_| Refused::Invalid("not a URL"))?].into(),
            },
            TorrentSource::File { filename, data } => qb::TorrentSource::TorrentFiles {
                torrents: vec![qb::TorrentFile { filename, data }],
            },
        };
        let given = |text: String| (!text.is_empty()).then_some(text);
        let flag = |set: bool| set.then(|| "true".to_owned());
        let arg = qb::AddTorrentArg {
            source,
            savepath: given(options.save_path),
            category: given(options.category),
            tags: given(options.tags.join(",")),
            skip_checking: flag(options.skip_checking),
            // The name qBittorrent 5 reads, and the one qBittorrent 4 reads.
            stopped: flag(options.stopped),
            paused: flag(options.stopped),
            rename: given(options.rename),
            sequential_download: flag(options.sequential_download),
            ..qb::AddTorrentArg::default()
        };
        Ok(self.qbit.add_torrent(arg).await?)
    }

    async fn manage(&self, ManageAction { hashes, kind }: ManageAction) -> Result<(), Refused> {
        let qbit = &self.qbit;
        let one = || match hashes.as_slice() {
            [hash] => Ok(hash.as_str()),
            _ => Err(Refused::Invalid("this action takes exactly one torrent")),
        };
        let all = || {
            let hashes: Vec<String> = hashes.iter().map(|hash| hash.as_str().to_owned()).collect();
            qb::Hashes::from(hashes)
        };
        match kind {
            ManageKind::Start => qbit.start_torrents(all()).await?,
            ManageKind::Stop => qbit.stop_torrents(all()).await?,
            ManageKind::ForceStart(force) => qbit.set_force_start(all(), force).await?,
            ManageKind::Recheck => qbit.recheck_torrents(all()).await?,
            ManageKind::Reannounce => qbit.reannounce_torrents(all()).await?,
            ManageKind::Delete { delete_files } => {
                qbit.delete_torrents(all(), delete_files).await?;
            }
            ManageKind::Rename(name) => {
                let name = qb::NonEmptyStr::new(name).ok_or(Refused::Invalid("empty name"))?;
                qbit.set_torrent_name(one()?, name).await?;
            }
            ManageKind::SetLocation(path) => qbit.set_torrent_location(all(), path).await?,
            ManageKind::SetCategory(category) => {
                qbit.set_torrent_category(all(), category).await?;
            }
            // qbit-rs joins the tags it is given with a line feed, and
            // qBittorrent splits them at commas: hand it one joined string.
            ManageKind::AddTags(tags) => {
                qbit.add_torrent_tags(all(), vec![tags.join(",")]).await?;
            }
            ManageKind::RemoveTags(tags) => qbit.remove_torrent_tags(all(), Some(tags)).await?,
            ManageKind::SetLimits {
                download_limit,
                upload_limit,
            } => {
                self.set_limit("api/v2/torrents/setDownloadLimit", &hashes, download_limit)
                    .await?;
                self.set_limit("api/v2/torrents/setUploadLimit", &hashes, upload_limit)
                    .await?;
            }
            ManageKind::SetFilePriority { indexes, priority } => {
                let indexes: Vec<i64> = indexes.into_iter().map(i64::from).collect();
                let priority = match priority {
                    FilePriority::DoNotDownload => qb::Priority::DoNotDownload,
                    FilePriority::Normal => qb::Priority::Normal,
                    FilePriority::High => qb::Priority::High,
                    FilePriority::Maximal => qb::Priority::Maximal,
                };
                qbit.set_file_priority(one()?, indexes, priority).await?;
            }
            ManageKind::MoveInQueue(QueueMove::Top) => qbit.maximal_priority(all()).await?,
            ManageKind::MoveInQueue(QueueMove::Up) => qbit.increase_priority(all()).await?,
            ManageKind::MoveInQueue(QueueMove::Down) => qbit.decrease_priority(all()).await?,
            ManageKind::MoveInQueue(QueueMove::Bottom) => qbit.minimal_priority(all()).await?,
            // qBittorrent can only toggle.
            ManageKind::SetAltSpeed(enabled) => {
                if qbit.get_speed_limits_mode().await? != enabled {
                    qbit.toggle_speed_limits_mode().await?;
                }
            }
            ManageKind::CreateCategory(category) => {
                let name = qb::NonEmptyStr::new(category.name)
                    .ok_or(Refused::Invalid("empty category name"))?;
                qbit.add_category(name, category.save_path).await?;
            }
            ManageKind::RemoveCategory(name) => qbit.remove_categories(vec![name]).await?,
        }
        Ok(())
    }

    async fn detail(&self, hash: &InfoHash) -> Result<TorrentDetail, qbit_rs::Error> {
        let hash = hash.as_str();
        let (properties, trackers, files) = tokio::try_join!(
            self.qbit.get_torrent_properties(hash),
            self.qbit.get_torrent_trackers(hash),
            self.qbit.get_torrent_contents(hash, None),
        )?;
        Ok(TorrentDetail {
            properties: properties_of(properties),
            trackers: trackers.into_iter().map(tracker).collect(),
            files: files.into_iter().map(file).collect(),
        })
    }

    async fn peers(&self, hash: &InfoHash) -> Result<Vec<Peer>, qbit_rs::Error> {
        let data = self.qbit.get_torrent_peers(hash.as_str(), None).await?;
        let mut peers: Vec<Peer> = data
            .peers
            .into_iter()
            .flatten()
            .map(|(address, peer)| Peer {
                address: address.to_string(),
                client: peer.client.unwrap_or_default(),
                country_code: peer.country_code.unwrap_or_default(),
                connection: peer.connection.unwrap_or_default(),
                flags: peer.flags.unwrap_or_default(),
                progress: peer.progress.unwrap_or_default(),
                download_speed: signed(peer.dl_speed.unwrap_or_default()),
                upload_speed: signed(peer.up_speed.unwrap_or_default()),
                downloaded: signed(peer.downloaded.unwrap_or_default()),
                uploaded: signed(peer.uploaded.unwrap_or_default()),
                relevance: peer.relevance.unwrap_or_default(),
            })
            .collect();
        // qBittorrent answers with a map: give its peers a steady order.
        peers.sort_by(|a, b| a.address.cmp(&b.address));
        Ok(peers)
    }
}

impl QbitClient {
    /// Set a speed limit of `hashes` in bytes per second; 0, or anything
    /// below, is unlimited. qbit-rs posts limits to the endpoints that read
    /// them, which changes nothing.
    async fn set_limit(
        &self,
        endpoint: &str,
        hashes: &[InfoHash],
        bytes_per_second: i64,
    ) -> Result<(), PollError> {
        let hashes: Vec<&str> = hashes.iter().map(InfoHash::as_str).collect();
        let form = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("hashes", &hashes.join("|"))
            .append_pair("limit", &bytes_per_second.max(0).to_string())
            .finish();
        self.http
            .post(self.base.join(endpoint)?)
            .timeout(HTTP_TIMEOUT)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(form)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    /// qBittorrent's preferences, around qbit-rs, which refuses an answer
    /// with a key it does not know or a value of an unexpected type.
    async fn preferences(&self) -> Result<QbPreferences, PollError> {
        let answer: serde_json::Map<String, serde_json::Value> = self
            .http
            .get(self.base.join("api/v2/app/preferences")?)
            .timeout(HTTP_TIMEOUT)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(preferences::from_json(&answer))
    }

    /// Change the preferences that are set in `change`, and no others.
    async fn set_preferences(&self, change: QbPreferences) -> Result<(), PollError> {
        let json = serde_json::Value::Object(preferences::to_json(change)).to_string();
        let form = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("json", &json)
            .finish();
        self.http
            .post(self.base.join("api/v2/app/setPreferences")?)
            .timeout(HTTP_TIMEOUT)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(form)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }
}

fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn narrow(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(if value < 0 { i32::MIN } else { i32::MAX })
}

fn properties_of(properties: qb::TorrentProperty) -> TorrentProperties {
    TorrentProperties {
        save_path: properties.save_path.unwrap_or_default(),
        comment: properties.comment.unwrap_or_default(),
        created_by: properties.created_by.unwrap_or_default(),
        created_at: properties.creation_date.unwrap_or_default(),
        piece_size: properties.piece_size.unwrap_or_default(),
        pieces_have: narrow(properties.pieces_have.unwrap_or_default()),
        pieces_total: narrow(properties.pieces_num.unwrap_or_default()),
        total_wasted: properties.total_wasted.unwrap_or_default(),
        time_elapsed_seconds: properties.time_elapsed.unwrap_or_default(),
        seeding_time_seconds: properties.seeding_time.unwrap_or_default(),
        connections: narrow(properties.nb_connections.unwrap_or_default()),
        connections_limit: narrow(properties.nb_connections_limit.unwrap_or_default()),
        download_speed_avg: properties.dl_speed_avg.unwrap_or_default(),
        upload_speed_avg: properties.up_speed_avg.unwrap_or_default(),
        reannounce_seconds: properties.reannounce.unwrap_or_default(),
    }
}

fn tracker(tracker: qb::Tracker) -> Tracker {
    Tracker {
        url: tracker.url,
        tier: narrow(tracker.tier),
        status: match tracker.status {
            qb::TrackerStatus::Disabled => 0,
            qb::TrackerStatus::NotContacted => 1,
            qb::TrackerStatus::Working => 2,
            qb::TrackerStatus::Updating => 3,
            qb::TrackerStatus::NotWorking => 4,
            qb::TrackerStatus::TrackerError => 5,
            qb::TrackerStatus::Unreachable => 6,
        },
        message: tracker.msg,
        peers: narrow(tracker.num_peers),
        seeds: narrow(tracker.num_seeds),
        leechers: narrow(tracker.num_leeches),
        downloaded: narrow(tracker.num_downloaded),
    }
}

fn file(file: qb::TorrentContent) -> TorrentFile {
    TorrentFile {
        index: u32::try_from(file.index).unwrap_or(u32::MAX),
        name: file.name,
        size: signed(file.size),
        progress: file.progress,
        priority: match file.priority {
            qb::Priority::DoNotDownload => FilePriority::DoNotDownload,
            // `Mixed` is a folder's priority; qBittorrent lists files.
            qb::Priority::Normal | qb::Priority::Mixed => FilePriority::Normal,
            qb::Priority::High => FilePriority::High,
            qb::Priority::Maximal => FilePriority::Maximal,
        },
        availability: file.availability,
    }
}
