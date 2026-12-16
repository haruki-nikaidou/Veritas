/** The order of the torrent list. */
import { stateLabel } from '#lib/states.js';
import type { TorrentView } from '#lib/torrents.js';

/** Every column of the list sorts by itself. */
export type SortKey =
	| 'name'
	| 'size'
	| 'total_size'
	| 'progress'
	| 'state'
	| 'seeds'
	| 'peers'
	| 'down'
	| 'up'
	| 'eta'
	| 'ratio'
	| 'category'
	| 'qb_category'
	| 'tags'
	| 'added'
	| 'completed'
	| 'last_activity'
	| 'downloaded'
	| 'uploaded'
	| 'remaining'
	| 'availability'
	| 'down_limit'
	| 'up_limit'
	| 'queue'
	| 'save_path'
	| 'tracker';

export interface Sort {
	key: SortKey;
	descending: boolean;
}

/** Newest first. */
export const DEFAULT_SORT: Sort = { key: 'added', descending: true };

const text = (a: string, b: string) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });

/** The keys that sort as text: A to Z first. Everything else sorts largest first. */
export const TEXT_KEYS: Partial<Record<SortKey, true>> = {
	name: true,
	state: true,
	category: true,
	qb_category: true,
	tags: true,
	save_path: true,
	tracker: true
};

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
	const compare: Record<SortKey, (a: TorrentView, b: TorrentView) => number> = {
		name: (a, b) => text(a.title || a.name, b.title || b.name),
		size: (a, b) => a.size - b.size,
		total_size: (a, b) => a.totalSize - b.totalSize,
		progress: (a, b) => a.progress - b.progress,
		state: (a, b) => text(stateLabel(a.state), stateLabel(b.state)),
		seeds: (a, b) => a.seedsConnected - b.seedsConnected || a.seedsTotal - b.seedsTotal,
		peers: (a, b) => a.leechersConnected - b.leechersConnected || a.leechersTotal - b.leechersTotal,
		down: (a, b) => a.downloadSpeed - b.downloadSpeed,
		up: (a, b) => a.uploadSpeed - b.uploadSpeed,
		eta: (a, b) => a.etaSeconds - b.etaSeconds,
		ratio: (a, b) => a.ratio - b.ratio,
		category: (a, b) => text(categoryName(a), categoryName(b)),
		qb_category: (a, b) => text(a.category, b.category),
		tags: (a, b) => text(a.tags.join(', '), b.tags.join(', ')),
		added: (a, b) => a.addedAt - b.addedAt,
		completed: (a, b) => a.completedAt - b.completedAt,
		last_activity: (a, b) => a.lastActivityAt - b.lastActivityAt,
		downloaded: (a, b) => a.downloaded - b.downloaded,
		uploaded: (a, b) => a.uploaded - b.uploaded,
		remaining: (a, b) => a.amountLeft - b.amountLeft,
		availability: (a, b) => a.availability - b.availability,
		// Unlimited (0 or less) is the largest limit.
		down_limit: (a, b) => limitRank(a.downloadLimit) - limitRank(b.downloadLimit),
		up_limit: (a, b) => limitRank(a.uploadLimit) - limitRank(b.uploadLimit),
		queue: (a, b) => a.priority - b.priority,
		save_path: (a, b) => text(a.savePath, b.savePath),
		tracker: (a, b) => text(a.tracker, b.tracker)
	};
	const by = compare[sort.key];
	const direction = sort.descending ? -1 : 1;
	return torrents.toSorted((a, b) => direction * by(a, b) || a.infoHash.localeCompare(b.infoHash));
}

function limitRank(bytesPerSecond: number): number {
	return bytesPerSecond > 0 ? bytesPerSecond : Number.POSITIVE_INFINITY;
}
