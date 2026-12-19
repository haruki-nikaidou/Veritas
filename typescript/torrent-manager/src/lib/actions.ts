/**
 * What a member can ask for on the selected torrents: the toolbar's buttons
 * and menu, and the rows' context menu, offer the same actions.
 */
import { isHttpError } from '@sveltejs/kit';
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
 * Await a remote `command`: what a button, a menu item or a switch does
 * without a form. Why it was refused toasts. `true` when it went through.
 */
export async function runCommand(call: Promise<unknown>): Promise<boolean> {
	try {
		await call;
		return true;
	} catch (e) {
		// Signed out meanwhile: loading the page again leads to the sign-in page.
		if (isHttpError(e, 401)) {
			location.reload();
			return false;
		}
		toast.error(isHttpError(e) ? e.body.message : m.error_network());
		return false;
	}
}
