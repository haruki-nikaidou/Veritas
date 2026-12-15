/** The order of the torrent list. */
import { stateLabel } from '#lib/states.js';
import type { TorrentView } from '#lib/torrents.js';

export type SortKey =
	| 'name'
	| 'size'
	| 'progress'
	| 'state'
	| 'seeds'
	| 'peers'
	| 'down'
	| 'up'
	| 'eta'
	| 'ratio'
	| 'category'
	| 'added';

export interface Sort {
	key: SortKey;
	descending: boolean;
}

/** Newest first. */
export const DEFAULT_SORT: Sort = { key: 'added', descending: true };

/**
 * `torrents` in the order `sort` asks for; ties keep the order of the
 * info-hashes, so the list does not shuffle between two polls.
 * `categoryName` gives the name of a torrent's category (`''` without one).
 */
export function sortTorrents(
	torrents: readonly TorrentView[],
	sort: Sort,
	categoryName: (torrent: TorrentView) => string
): TorrentView[] {
	const text = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });
	const compare: Record<SortKey, (a: TorrentView, b: TorrentView) => number> = {
		name: (a, b) => text(a.title || a.name, b.title || b.name),
		size: (a, b) => a.size - b.size,
		progress: (a, b) => a.progress - b.progress,
		state: (a, b) => text(stateLabel(a.state), stateLabel(b.state)),
		seeds: (a, b) => a.seedsConnected - b.seedsConnected || a.seedsTotal - b.seedsTotal,
		peers: (a, b) => a.leechersConnected - b.leechersConnected || a.leechersTotal - b.leechersTotal,
		down: (a, b) => a.downloadSpeed - b.downloadSpeed,
		up: (a, b) => a.uploadSpeed - b.uploadSpeed,
		eta: (a, b) => a.etaSeconds - b.etaSeconds,
		ratio: (a, b) => a.ratio - b.ratio,
		category: (a, b) => text(categoryName(a), categoryName(b)),
		added: (a, b) => a.addedAt - b.addedAt
	};
	const by = compare[sort.key];
	const direction = sort.descending ? -1 : 1;
	return torrents.toSorted((a, b) => direction * by(a, b) || a.infoHash.localeCompare(b.infoHash));
}
