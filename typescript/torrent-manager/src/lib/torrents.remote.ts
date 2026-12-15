import { error } from '@sveltejs/kit';
import { getRequestEvent, query } from '$app/server';
import { TorrentServiceDefinition } from 'app-protobuf/torrent/api/torrent';
import { required } from '#lib/server/calls.js';
import { detailOf, overviewOf, peerView } from '#lib/server/torrents.js';
import type { DetailView, Overview, PeerView } from '#lib/torrents.js';

const INFO_HASH = /^[0-9a-f]{40}$/;

/** TorrentService for the member of this request; it checks every call. */
function torrents() {
	return getRequestEvent().locals.grpc.api(TorrentServiceDefinition);
}

/** The info-hash a query was called with; anything else is a bad request. */
function hashOf(arg: unknown): string {
	if (typeof arg !== 'string' || !INFO_HASH.test(arg)) error(400, 'Bad request');
	return arg;
}

/**
 * Every torrent with its metadata, the state of the agent, and qBittorrent's
 * totals, categories and tags: what the torrent list polls.
 */
export const overview = query(
	async (): Promise<Overview> => overviewOf(await required(torrents().listTorrents({})))
);

/** A torrent's properties, trackers and files, asked of qBittorrent now. */
export const detail = query('unchecked', async (hash: string): Promise<DetailView> => {
	const { detail } = await required(torrents().getTorrentDetail({ infoHash: hashOf(hash) }));
	return detailOf(detail);
});

/** A torrent's connected peers, asked of qBittorrent now. */
export const peers = query('unchecked', async (hash: string): Promise<PeerView[]> => {
	const { peers } = await required(torrents().getTorrentPeers({ infoHash: hashOf(hash) }));
	return peers.map(peerView);
});

/**
 * The info-hashes of the torrents matching `q`, best match first; only
 * those of the category `categoryId` when it is not `null`.
 */
export const search = query(
	'unchecked',
	async (arg: { q: string; categoryId: string | null }): Promise<string[]> => {
		const { q, categoryId } = arg ?? {};
		if (typeof q !== 'string' || (categoryId !== null && typeof categoryId !== 'string')) {
			error(400, 'Bad request');
		}
		const { infoHashes } = await required(
			torrents().searchTorrents({ query: q, categoryId: categoryId ?? undefined })
		);
		return infoHashes;
	}
);
