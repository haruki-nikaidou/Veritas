/**
 * What a member can ask for on the selected torrents: the toolbar's buttons
 * and menu, and the rows' context menu, offer the same actions.
 */
import { applyAction, deserialize } from '$app/forms';
import {
	IconArrowBarToDown,
	IconArrowBarToUp,
	IconArrowDown,
	IconArrowUp,
	IconBolt,
	IconCategory,
	IconCursorText,
	IconFolderSymlink,
	IconGauge,
	IconInfoCircle,
	IconPencil,
	IconPlayerPlay,
	IconPlayerStop,
	IconRefresh,
	IconSpeakerphone,
	IconTags,
	IconTrash,
	type Icon
} from '@tabler/icons-svelte';
import { toast } from 'svelte-sonner';
import { formAction } from '#lib/form-action.js';
import { m } from '#lib/paraglide/messages.js';

export type TorrentAction =
	| 'details'
	| 'metadata'
	| 'start'
	| 'stop'
	| 'force_start'
	| 'recheck'
	| 'reannounce'
	| 'rename'
	| 'move'
	| 'qb_category'
	| 'tags'
	| 'limits'
	| 'queue_top'
	| 'queue_up'
	| 'queue_down'
	| 'queue_bottom'
	| 'delete';

export interface ActionEntry {
	action: TorrentAction;
	label: () => string;
	icon: Icon;
	/** For exactly one torrent. */
	single?: true;
	/** Changes qBittorrent: needs `torrents.manage` and a connected agent. */
	manage?: true;
}

/** Open to everyone who reached the page. */
export const VIEW_ACTIONS: ActionEntry[] = [
	{ action: 'details', label: m.action_details, icon: IconInfoCircle, single: true },
	{ action: 'metadata', label: m.action_metadata, icon: IconPencil, single: true }
];

export const START: ActionEntry = { action: 'start', label: m.action_start, icon: IconPlayerPlay, manage: true };
export const STOP: ActionEntry = { action: 'stop', label: m.action_stop, icon: IconPlayerStop, manage: true };
export const DELETE: ActionEntry = { action: 'delete', label: m.action_delete, icon: IconTrash, manage: true };

/** The rest of the manage actions, in the groups a menu separates. */
export const MORE_ACTIONS: ActionEntry[][] = [
	[
		{ action: 'force_start', label: m.action_force_start, icon: IconBolt, manage: true },
		{ action: 'recheck', label: m.action_recheck, icon: IconRefresh, manage: true },
		{ action: 'reannounce', label: m.action_reannounce, icon: IconSpeakerphone, manage: true }
	],
	[
		{ action: 'rename', label: m.action_rename, icon: IconCursorText, single: true, manage: true },
		{ action: 'move', label: m.action_move, icon: IconFolderSymlink, manage: true },
		{ action: 'qb_category', label: m.action_qb_category, icon: IconCategory, manage: true },
		{ action: 'tags', label: m.action_tags, icon: IconTags, manage: true },
		{ action: 'limits', label: m.action_limits, icon: IconGauge, manage: true }
	],
	[
		{ action: 'queue_top', label: m.action_queue_top, icon: IconArrowBarToUp, manage: true },
		{ action: 'queue_up', label: m.action_queue_up, icon: IconArrowUp, manage: true },
		{ action: 'queue_down', label: m.action_queue_down, icon: IconArrowDown, manage: true },
		{ action: 'queue_bottom', label: m.action_queue_bottom, icon: IconArrowBarToDown, manage: true }
	]
];

/**
 * Post `fields` to this page's form action `name` without a form: what a
 * button, a menu item or a switch does. The result becomes the page's
 * `form`, as a submitted form's would. `true` when the action succeeded.
 */
export async function submitAction(name: string, fields: Iterable<[string, string]>): Promise<boolean> {
	const body = new FormData();
	for (const [key, value] of fields) body.append(key, value);
	let response: Response;
	try {
		response = await fetch(formAction(name), {
			method: 'POST',
			body,
			headers: { accept: 'application/json', 'x-sveltekit-action': 'true' }
		});
	} catch {
		toast.error(m.error_network());
		return false;
	}
	// Signed out meanwhile: loading the page again leads to the sign-in page.
	if (response.status === 401) {
		location.reload();
		return false;
	}
	const result = deserialize(await response.text());
	// Not `applyAction`: it would replace the page with the error page.
	if (result.type === 'error') {
		toast.error(result.error.message);
		return false;
	}
	await applyAction(result);
	return result.type === 'success';
}
