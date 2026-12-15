/** qBittorrent's torrent states as the pages show and filter them. */
import type { BadgeVariant } from '#lib/components/ui/badge/index.js';
import { m } from '#lib/paraglide/messages.js';
import type { TorrentStateName, TorrentView } from '#lib/torrents.js';

interface StateInfo {
	/** The status filter the state belongs to, if one. */
	group: 'downloading' | 'seeding' | 'stopped' | 'errored' | null;
	/** Whether the "Stalled" filter shows it too. */
	stalled?: true;
	label: () => string;
	variant: BadgeVariant;
}

const STATES: Record<TorrentStateName, StateInfo> = {
	UNSPECIFIED: { group: null, label: m.state_unknown, variant: 'outline' },
	ERROR: { group: 'errored', label: m.state_error, variant: 'destructive' },
	MISSING_FILES: { group: 'errored', label: m.state_missing_files, variant: 'destructive' },
	UPLOADING: { group: 'seeding', label: m.state_seeding, variant: 'secondary' },
	STOPPED_UP: { group: 'stopped', label: m.state_completed, variant: 'outline' },
	QUEUED_UP: { group: 'seeding', label: m.state_queued, variant: 'outline' },
	STALLED_UP: { group: 'seeding', stalled: true, label: m.state_seeding, variant: 'secondary' },
	CHECKING_UP: { group: 'seeding', label: m.state_checking, variant: 'outline' },
	FORCED_UP: { group: 'seeding', label: m.state_forced_seeding, variant: 'secondary' },
	ALLOCATING: { group: 'downloading', label: m.state_allocating, variant: 'outline' },
	DOWNLOADING: { group: 'downloading', label: m.state_downloading, variant: 'default' },
	META_DL: { group: 'downloading', label: m.state_metadata, variant: 'default' },
	STOPPED_DL: { group: 'stopped', label: m.state_stopped, variant: 'outline' },
	QUEUED_DL: { group: 'downloading', label: m.state_queued, variant: 'outline' },
	STALLED_DL: { group: 'downloading', stalled: true, label: m.state_stalled, variant: 'outline' },
	CHECKING_DL: { group: 'downloading', label: m.state_checking, variant: 'outline' },
	FORCED_DL: { group: 'downloading', label: m.state_forced_downloading, variant: 'default' },
	CHECKING_RESUME_DATA: { group: null, label: m.state_checking_resume, variant: 'outline' },
	MOVING: { group: null, label: m.state_moving, variant: 'outline' }
};

export function stateLabel(state: TorrentStateName): string {
	return STATES[state].label();
}

export function stateVariant(state: TorrentStateName): BadgeVariant {
	return STATES[state].variant;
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
