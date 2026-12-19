import { error } from '@sveltejs/kit';
import { command, form, getRequestEvent, query } from '$app/server';
import { FilePriority, QueueMove, type ManageAction, type TorrentSource } from 'app-protobuf/torrent/api/common';
import { TorrentServiceDefinition } from 'app-protobuf/torrent/api/torrent';
import { m } from '#lib/paraglide/messages.js';
import { attempt, required } from '#lib/server/calls.js';
import { checked, field, limitOf, listOf, refuse, values } from '#lib/server/form.js';
import { detailOf, overviewOf, peerView } from '#lib/server/torrents.js';
import { MAX_TORRENT_FILE_BYTES, type DetailView, type Overview, type PeerView } from '#lib/torrents.js';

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

/**
 * Add a torrent from `url` (a .torrent URL or a magnet link) or the
 * uploaded `file`. Which permission that takes is TorrentService's to
 * decide, from the known sources.
 */
export const addTorrent = form(
	'unchecked',
	async (data: {
		url: string;
		file: File;
		save_path: string;
		category: string;
		tags: string;
		stopped: boolean;
		skip_checking: boolean;
		sequential: boolean;
		rename: string;
	}) => {
		const url = field(data, 'url').trim();
		const file: unknown = data.file;
		let source: TorrentSource;
		if (file instanceof File && file.size > 0) {
			if (file.size > MAX_TORRENT_FILE_BYTES) refuse({ error: 'invalid', detail: m.add_file_too_large() });
			source = { file: { filename: file.name, data: new Uint8Array(await file.arrayBuffer()) } };
		} else if (url !== '') {
			source = { url };
		} else {
			refuse({ error: 'invalid' });
		}
		await attempt(() =>
			torrents().addTorrent({
				source,
				options: {
					savePath: field(data, 'save_path').trim(),
					category: field(data, 'category'),
					tags: listOf(field(data, 'tags')),
					stopped: checked(data, 'stopped'),
					skipChecking: checked(data, 'skip_checking'),
					sequentialDownload: checked(data, 'sequential'),
					rename: field(data, 'rename').trim()
				}
			})
		);
		return { done: 'add' as const };
	}
);

/**
 * What a change to qBittorrent is given: `action` names the member of
 * `ManageAction`, `hashes` the torrents; the rest are the values some
 * actions take.
 */
type ManageInput = {
	action: string;
	hashes: string[];
	value: string;
	delete_files: boolean;
	download_limit: string;
	upload_limit: string;
	indexes: string[];
	priority: string;
	direction: string;
	name: string;
	save_path: string;
};

const FILE_PRIORITIES: Record<string, FilePriority> = {
	DO_NOT_DOWNLOAD: FilePriority.DO_NOT_DOWNLOAD,
	NORMAL: FilePriority.NORMAL,
	HIGH: FilePriority.HIGH,
	MAXIMAL: FilePriority.MAXIMAL
};

const QUEUE_MOVES: Record<string, QueueMove> = {
	top: QueueMove.TOP,
	up: QueueMove.UP,
	down: QueueMove.DOWN,
	bottom: QueueMove.BOTTOM
};

/** The change `data` asks for; `null` when it makes no sense. TorrentService checks the rest. */
function manageAction(data: Partial<ManageInput>): ManageAction | null {
	const infoHashes = values(data, 'hashes');
	const value = field(data, 'value');
	switch (field(data, 'action')) {
		case 'start':
			return { infoHashes, start: {} };
		case 'stop':
			return { infoHashes, stop: {} };
		case 'force_start':
			return { infoHashes, forceStart: value !== 'false' };
		case 'recheck':
			return { infoHashes, recheck: {} };
		case 'reannounce':
			return { infoHashes, reannounce: {} };
		case 'delete':
			return { infoHashes, delete: { deleteFiles: checked(data, 'delete_files') } };
		case 'rename':
			return { infoHashes, rename: value.trim() };
		case 'set_location':
			return { infoHashes, setLocation: value.trim() };
		case 'set_category':
			return { infoHashes, setCategory: value };
		case 'add_tags':
			return { infoHashes, addTags: { tags: listOf(value) } };
		case 'remove_tags':
			return { infoHashes, removeTags: { tags: listOf(value) } };
		case 'set_limits': {
			const downloadLimit = limitOf(data, 'download_limit');
			const uploadLimit = limitOf(data, 'upload_limit');
			if (downloadLimit === null || uploadLimit === null) return null;
			return { infoHashes, setLimits: { downloadLimit, uploadLimit } };
		}
		case 'set_file_priority': {
			const indexes = values(data, 'indexes').map(Number);
			const priority = FILE_PRIORITIES[field(data, 'priority')];
			if (priority === undefined || indexes.some((index) => !Number.isInteger(index) || index < 0)) return null;
			return { infoHashes, setFilePriority: { indexes, priority } };
		}
		case 'move_in_queue': {
			const moveInQueue = QUEUE_MOVES[field(data, 'direction')];
			return moveInQueue === undefined ? null : { infoHashes, moveInQueue };
		}
		case 'create_category':
			return {
				infoHashes: [],
				createCategory: { name: field(data, 'name').trim(), savePath: field(data, 'save_path').trim() }
			};
		case 'remove_category':
			return { infoHashes: [], removeCategory: value };
		default:
			return null;
	}
}

/**
 * Change qBittorrent, from a dialog: one `ManageAction`. Each dialog is its
 * own form, `manageTorrents.for(dialog)`.
 */
export const manageTorrents = form('unchecked', async (data: ManageInput) => {
	const action = manageAction(data) ?? refuse({ error: 'invalid' });
	await attempt(() => torrents().manageTorrents({ action }));
	return { done: 'manage' as const };
});

/**
 * Change qBittorrent without a form (a button, a menu item, a file's
 * priority): one `ManageAction`, taken as `manageTorrents` takes it.
 */
export const manage = command('unchecked', async (arg: Partial<ManageInput>): Promise<void> => {
	if (typeof arg !== 'object' || arg === null) error(400, 'Bad request');
	const action = manageAction(arg) ?? error(400, m.error_invalid());
	await required(torrents().manageTorrents({ action }));
});

/**
 * Replace a torrent's title, category and attributes. Attributes are the
 * rows of `attributes`; a row without a key is dropped.
 */
export const saveMetadata = form(
	'unchecked',
	async (data: { hash: string; title: string; category_id: string; attributes: { key: string; value: string }[] }) => {
		const rows: unknown[] = Array.isArray(data.attributes) ? data.attributes : [];
		const attributes = Object.fromEntries(
			rows
				.filter((row): row is Record<'key' | 'value', unknown> => typeof row === 'object' && row !== null)
				.map((row): [string, string] => [field(row, 'key').trim(), field(row, 'value')])
				.filter(([key]) => key !== '')
		);
		await attempt(() =>
			torrents().updateTorrentMetadata({
				infoHash: field(data, 'hash'),
				metadata: {
					title: field(data, 'title').trim(),
					categoryId: field(data, 'category_id') || undefined,
					attributes
				}
			})
		);
		return { done: 'metadata' as const };
	}
);
