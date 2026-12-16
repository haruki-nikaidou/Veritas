/**
 * qBittorrent's preferences as the Settings page shows and posts them: one
 * form field per `QbPreferences` field, named as in the proto. A preference
 * qBittorrent did not report is absent, and its field is neither shown nor
 * posted, so it stays as it is.
 */

/** How a preference is entered and sent. */
export type PreferenceKind =
	| 'path'
	| 'lines'
	| 'bool'
	| 'port'
	/** A number of connections or torrents; empty is unlimited (-1). */
	| 'count'
	/** Entered in KiB/s, kept in bytes/s; empty or 0 is unlimited. */
	| 'speed'
	| 'ratio'
	| 'minutes'
	| 'content_layout'
	| 'peer_protocol'
	| 'encryption'
	| 'share_limit_action';

export const PREFERENCE_KINDS = {
	save_path: 'path',
	temp_path_enabled: 'bool',
	temp_path: 'path',
	add_stopped: 'bool',
	add_to_top_of_queue: 'bool',
	preallocate_all: 'bool',
	incomplete_files_ext: 'bool',
	auto_tmm_enabled: 'bool',
	content_layout: 'content_layout',
	listen_port: 'port',
	upnp: 'bool',
	peer_protocol: 'peer_protocol',
	max_connections: 'count',
	max_connections_per_torrent: 'count',
	max_uploads: 'count',
	max_uploads_per_torrent: 'count',
	download_limit: 'speed',
	upload_limit: 'speed',
	alt_download_limit: 'speed',
	alt_upload_limit: 'speed',
	limit_utp_rate: 'bool',
	limit_tcp_overhead: 'bool',
	limit_lan_peers: 'bool',
	dht: 'bool',
	pex: 'bool',
	lsd: 'bool',
	encryption: 'encryption',
	anonymous_mode: 'bool',
	queueing_enabled: 'bool',
	max_active_downloads: 'count',
	max_active_uploads: 'count',
	max_active_torrents: 'count',
	dont_count_slow_torrents: 'bool',
	max_ratio_enabled: 'bool',
	max_ratio: 'ratio',
	max_seeding_time_enabled: 'bool',
	max_seeding_time_minutes: 'minutes',
	share_limit_action: 'share_limit_action',
	add_trackers_enabled: 'bool',
	add_trackers: 'lines'
} as const satisfies Record<string, PreferenceKind>;

export type PreferenceName = keyof typeof PREFERENCE_KINDS;

/** The choices of each kind of choice, by the name of the proto enum's value. */
export const CHOICES = {
	content_layout: ['ORIGINAL', 'SUBFOLDER', 'NO_SUBFOLDER'],
	peer_protocol: ['TCP_AND_UTP', 'TCP', 'UTP'],
	encryption: ['PREFER', 'REQUIRE', 'DISABLE'],
	share_limit_action: ['STOP', 'REMOVE', 'REMOVE_WITH_FILES', 'SUPER_SEEDING']
} as const;

type ChoiceKind = keyof typeof CHOICES;

type ValueOf<K extends PreferenceKind> = K extends 'path' | 'lines'
	? string
	: K extends 'bool'
		? boolean
		: K extends ChoiceKind
			? (typeof CHOICES)[K][number]
			: number;

/** The preferences qBittorrent reported; speeds in bytes/s. */
export type PreferencesView = {
	[N in PreferenceName]?: ValueOf<(typeof PREFERENCE_KINDS)[N]>;
};
