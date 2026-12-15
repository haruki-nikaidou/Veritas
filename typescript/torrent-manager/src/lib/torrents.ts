/**
 * What the server hands the pages: the `app.torrent.api` messages as plain
 * data, which crosses to the browser. Every `int64` is a `number` (sizes and
 * times stay far below 2^53) and every enum its name.
 */
import type { FilePriority, TorrentState } from 'app-protobuf/torrent/api/common';

export type TorrentStateName = Exclude<keyof typeof TorrentState, 'UNRECOGNIZED'>;
export type FilePriorityName = Exclude<keyof typeof FilePriority, 'UNRECOGNIZED'>;

/** What the member may do, beyond seeing the torrents and editing their metadata. */
export interface Can {
	/** Add a torrent from a known source. */
	add: boolean;
	/** Add a torrent from any URL, magnet link or file. */
	addArbitrary: boolean;
	/** Change qBittorrent, and the categories and known sources. */
	manage: boolean;
}

/** A category members file torrents under. Not qBittorrent's. */
export interface CategoryView {
	id: string;
	name: string;
}

/** A torrent as qBittorrent reports it, with the metadata members gave it. */
export interface TorrentView {
	infoHash: string;
	name: string;
	state: TorrentStateName;
	/** 0..1 */
	progress: number;
	size: number;
	totalSize: number;
	downloaded: number;
	uploaded: number;
	amountLeft: number;
	downloadSpeed: number;
	uploadSpeed: number;
	/** {@link UNKNOWN_ETA} and up: unknown */
	etaSeconds: number;
	ratio: number;
	seedsConnected: number;
	seedsTotal: number;
	leechersConnected: number;
	leechersTotal: number;
	/** qBittorrent's category; empty: none */
	category: string;
	/** qBittorrent's tags */
	tags: string[];
	savePath: string;
	contentPath: string;
	tracker: string;
	/** Unix seconds, as every time here. */
	addedAt: number;
	/** <= 0: not completed */
	completedAt: number;
	lastActivityAt: number;
	/** bytes/s; <= 0: unlimited */
	downloadLimit: number;
	uploadLimit: number;
	/** queue position; <= 0: not queued */
	priority: number;
	forceStart: boolean;
	sequentialDownload: boolean;
	private: boolean;
	availability: number;
	/** empty: none */
	title: string;
	/** `null`: uncategorized */
	categoryId: string | null;
	attributes: Record<string, string>;
}

/** The largest .torrent file `AddTorrent` takes (`MAX_TORRENT_FILE_BYTES` in `torrent::model`). */
export const MAX_TORRENT_FILE_BYTES = 8 * 1024 * 1024;

/** The ETA qBittorrent reports for "unknown". */
export const UNKNOWN_ETA = 8640000;

export interface AgentView {
	connected: boolean;
	qbittorrentReachable: boolean;
	agentVersion: string;
	qbittorrentVersion: string;
}

export interface TransferView {
	downloadSpeed: number;
	uploadSpeed: number;
	/** bytes/s; 0: unlimited */
	downloadLimit: number;
	uploadLimit: number;
	altSpeedEnabled: boolean;
	freeSpace: number;
}

export interface QbCategoryView {
	name: string;
	savePath: string;
}

/** Everything the torrent list shows; the last known state while the agent is away. */
export interface Overview {
	agent: AgentView;
	torrents: TorrentView[];
	transfer: TransferView;
	qbCategories: QbCategoryView[];
	qbTags: string[];
}

export interface PropertiesView {
	savePath: string;
	comment: string;
	createdBy: string;
	createdAt: number;
	pieceSize: number;
	piecesHave: number;
	piecesTotal: number;
	totalWasted: number;
	timeElapsedSeconds: number;
	seedingTimeSeconds: number;
	connections: number;
	connectionsLimit: number;
	downloadSpeedAvg: number;
	uploadSpeedAvg: number;
	reannounceSeconds: number;
}

export interface TrackerView {
	url: string;
	tier: number;
	/** qBittorrent's 0..4 */
	status: number;
	message: string;
	peers: number;
	seeds: number;
	leechers: number;
	downloaded: number;
}

export interface FileView {
	index: number;
	name: string;
	size: number;
	progress: number;
	priority: FilePriorityName;
	availability: number;
}

export interface DetailView {
	properties: PropertiesView | null;
	trackers: TrackerView[];
	files: FileView[];
}

export interface PeerView {
	/** ip:port */
	address: string;
	client: string;
	countryCode: string;
	connection: string;
	flags: string;
	progress: number;
	downloadSpeed: number;
	uploadSpeed: number;
	downloaded: number;
	uploaded: number;
	relevance: number;
}
