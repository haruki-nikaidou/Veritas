/** The filter list beside the torrents: one choice per group. */
import { matchesStatus, type StatusFilter } from '#lib/states.js';
import type { TorrentView } from '#lib/torrents.js';

export interface Filters {
	status: StatusFilter;
	/** A category's ID; `''`: uncategorized; `null`: any. */
	category: string | null;
	/** One of qBittorrent's categories; `''`: none; `null`: any. */
	qbCategory: string | null;
	/** One of qBittorrent's tags; `''`: untagged; `null`: any. */
	tag: string | null;
}

export const NO_FILTERS: Filters = { status: 'all', category: null, qbCategory: null, tag: null };

/** Whether every group of `filters` shows `torrent`. */
export function matchesFilters(torrent: TorrentView, filters: Filters): boolean {
	return (
		matchesStatus(torrent, filters.status) &&
		(filters.category === null || (torrent.categoryId ?? '') === filters.category) &&
		(filters.qbCategory === null || torrent.category === filters.qbCategory) &&
		(filters.tag === null || (filters.tag === '' ? torrent.tags.length === 0 : torrent.tags.includes(filters.tag)))
	);
}
