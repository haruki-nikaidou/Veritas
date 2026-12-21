/** qBittorrent's torrent states as the pages show and filter them. */
import type { TagProps } from 'carbon-components-svelte/src/Tag/Tag.svelte';
import { m } from '#lib/paraglide/messages.js';
import type { TorrentStateName, TorrentView } from '#lib/torrents.js';

/** The Carbon tag colours a state shows in. */
export type StateTag = NonNullable<TagProps['type']>;

interface StateInfo {
	/** The status filter the state belongs to, if one. */
	group: 'downloading' | 'seeding' | 'stopped' | 'errored' | null;
	/** Whether the "Stalled" filter shows it too. */
	stalled?: true;
	label: () => string;
	/** The colour of its tag. */
	tag: StateTag;
}

const STATES: Record<TorrentStateName, StateInfo> = {
	UNSPECIFIED: { group: null, label: m.state_unknown, tag: 'gray' },
	ERROR: { group: 'errored', label: m.state_error, tag: 'red' },
	MISSING_FILES: { group: 'errored', label: m.state_missing_files, tag: 'red' },
	UPLOADING: { group: 'seeding', label: m.state_seeding, tag: 'green' },
	STOPPED_UP: { group: 'stopped', label: m.state_completed, tag: 'gray' },
	QUEUED_UP: { group: 'seeding', label: m.state_queued, tag: 'gray' },
	STALLED_UP: { group: 'seeding', stalled: true, label: m.state_seeding, tag: 'green' },
	CHECKING_UP: { group: 'seeding', label: m.state_checking, tag: 'gray' },
	FORCED_UP: { group: 'seeding', label: m.state_forced_seeding, tag: 'green' },
	ALLOCATING: { group: 'downloading', label: m.state_allocating, tag: 'gray' },
	DOWNLOADING: { group: 'downloading', label: m.state_downloading, tag: 'blue' },
	META_DL: { group: 'downloading', label: m.state_metadata, tag: 'blue' },
	STOPPED_DL: { group: 'stopped', label: m.state_stopped, tag: 'gray' },
	QUEUED_DL: { group: 'downloading', label: m.state_queued, tag: 'gray' },
	STALLED_DL: { group: 'downloading', stalled: true, label: m.state_stalled, tag: 'gray' },
	CHECKING_DL: { group: 'downloading', label: m.state_checking, tag: 'gray' },
	FORCED_DL: { group: 'downloading', label: m.state_forced_downloading, tag: 'blue' },
	CHECKING_RESUME_DATA: { group: null, label: m.state_checking_resume, tag: 'gray' },
	MOVING: { group: null, label: m.state_moving, tag: 'gray' }
};

export function stateLabel(state: TorrentStateName): string {
	return STATES[state].label();
}

export function stateTag(state: TorrentStateName): StateTag {
	return STATES[state].tag;
}

/** The choices of the status filter, in the order shown. */
export const STATUS_FILTERS = [
	'all',
	'downloading',
	'seeding',
	'completed',
	'stopped',
	'active',
	'stalled',
	'errored'
] as const;

export type StatusFilter = (typeof STATUS_FILTERS)[number];

export const STATUS_LABELS: Record<StatusFilter, () => string> = {
	all: m.filter_all,
	downloading: m.filter_downloading,
	seeding: m.filter_seeding,
	completed: m.filter_completed,
	stopped: m.filter_stopped,
	active: m.filter_active,
	stalled: m.filter_stalled,
	errored: m.filter_errored
};

/** Whether the status filter `filter` shows `torrent`. */
export function matchesStatus(torrent: TorrentView, filter: StatusFilter): boolean {
	const state = STATES[torrent.state];
	switch (filter) {
		case 'all':
			return true;
		case 'completed':
			return torrent.progress === 1;
		case 'active':
			return torrent.downloadSpeed > 0 || torrent.uploadSpeed > 0;
		case 'stalled':
			return state.stalled === true;
		default:
			return state.group === filter;
	}
}
