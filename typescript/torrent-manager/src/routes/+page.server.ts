import { CategoryServiceDefinition } from 'app-protobuf/torrent/api/category';
import { FilePriority, QueueMove, type ManageAction, type TorrentSource } from 'app-protobuf/torrent/api/common';
import { SourceServiceDefinition } from 'app-protobuf/torrent/api/source';
import { TorrentServiceDefinition } from 'app-protobuf/torrent/api/torrent';
import { m } from '#lib/paraglide/messages.js';
import { attempt, field, fields, invalid, listOf, required } from '#lib/server/calls.js';
import { MAX_TORRENT_FILE_BYTES } from '#lib/torrents.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * What the torrent list needs beside the torrents themselves, which it
 * polls (`#lib/torrents.remote.js`): the categories to file them under, and
 * the hosts a member with only `torrents.add` may add from.
 */
export const load: PageServerLoad = async ({ locals }) => {
	const [{ categories }, { hosts }] = await Promise.all([
		required(locals.grpc.api(CategoryServiceDefinition).listCategories({})),
		required(locals.grpc.api(SourceServiceDefinition).getKnownSources({}))
	]);
	return { categories: categories.map(({ id, name }) => ({ id, name })), hosts };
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

/**
 * A speed limit field, entered in KiB/s, as bytes/s: 0 (unlimited) when
 * empty, `null` when not a number.
 */
function limitOf(data: FormData, name: string): bigint | null {
	const text = field(data, name).trim();
	if (text === '') return 0n;
	const kib = Number(text);
	return Number.isFinite(kib) && kib >= 0 ? BigInt(Math.round(kib * 1024)) : null;
}

/**
 * The change a `manage` form asks for: `action` names the member of
 * `ManageAction`, `hash` the torrents. `null` when the form makes no sense;
 * TorrentService checks the rest.
 */
function manageAction(data: FormData): ManageAction | null {
	const infoHashes = fields(data, 'hash');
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
			return { infoHashes, delete: { deleteFiles: data.has('delete_files') } };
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
			const indexes = fields(data, 'index').map(Number);
			const priority = FILE_PRIORITIES[field(data, 'priority')];
			if (priority === undefined || indexes.some((index) => !Number.isInteger(index) || index < 0)) return null;
			return { infoHashes, setFilePriority: { indexes, priority } };
		}
		case 'move_in_queue': {
			const moveInQueue = QUEUE_MOVES[field(data, 'direction')];
			return moveInQueue === undefined ? null : { infoHashes, moveInQueue };
		}
		case 'set_alt_speed':
			return { infoHashes: [], setAltSpeed: value === 'true' };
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

export const actions = {
	/**
	 * Add a torrent from `url` (a .torrent URL or a magnet link) or the
	 * uploaded `file`. Which permission that takes is TorrentService's to
	 * decide, from the known sources.
	 */
	add: async ({ locals, request }) => {
		const data = await request.formData();
		const url = field(data, 'url').trim();
		const file = data.get('file');
		let source: TorrentSource;
		if (file instanceof File && file.size > 0) {
			if (file.size > MAX_TORRENT_FILE_BYTES) return invalid(m.add_file_too_large());
			source = { file: { filename: file.name, data: new Uint8Array(await file.arrayBuffer()) } };
		} else if (url !== '') {
			source = { url };
		} else {
			return invalid();
		}
		return attempt(async () => {
			await locals.grpc.api(TorrentServiceDefinition).addTorrent({
				source,
				options: {
					savePath: field(data, 'save_path').trim(),
					category: field(data, 'category'),
					tags: listOf(field(data, 'tags')),
					stopped: data.has('stopped'),
					skipChecking: data.has('skip_checking'),
					sequentialDownload: data.has('sequential'),
					rename: field(data, 'rename').trim()
				}
			});
			return { done: 'add' as const };
		});
	},

	/** Change qBittorrent: one `ManageAction`. */
	manage: async ({ locals, request }) => {
		const action = manageAction(await request.formData());
		if (action === null) return invalid();
		return attempt(async () => {
			await locals.grpc.api(TorrentServiceDefinition).manageTorrents({ action });
			return { done: 'manage' as const };
		});
	},

	/**
	 * Replace a torrent's title, category and attributes. Attributes are the
	 * `attr_key` and `attr_value` fields, paired in order; a row without a
	 * key is dropped.
	 */
	metadata: async ({ locals, request }) => {
		const data = await request.formData();
		const values = fields(data, 'attr_value');
		const attributes = Object.fromEntries(
			fields(data, 'attr_key')
				.map((key, row): [string, string] => [key.trim(), values[row] ?? ''])
				.filter(([key]) => key !== '')
		);
		return attempt(async () => {
			await locals.grpc.api(TorrentServiceDefinition).updateTorrentMetadata({
				infoHash: field(data, 'hash'),
				metadata: {
					title: field(data, 'title').trim(),
					categoryId: field(data, 'category_id') || undefined,
					attributes
				}
			});
			return { done: 'metadata' as const };
		});
	}
} satisfies Actions;
