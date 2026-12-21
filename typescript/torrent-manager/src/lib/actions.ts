/**
 * What a member can ask for on the selected torrents: the toolbar's buttons
 * and menu, and the rows' context menu, offer the same actions.
 */
import { isHttpError } from '@sveltejs/kit';
import type AnyIcon from 'carbon-icons-svelte/lib/Add.svelte';
import ArrowDown from 'carbon-icons-svelte/lib/ArrowDown.svelte';
import ArrowUp from 'carbon-icons-svelte/lib/ArrowUp.svelte';
import Bullhorn from 'carbon-icons-svelte/lib/Bullhorn.svelte';
import Category from 'carbon-icons-svelte/lib/Category.svelte';
import DownToBottom from 'carbon-icons-svelte/lib/DownToBottom.svelte';
import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
import Flash from 'carbon-icons-svelte/lib/Flash.svelte';
import FolderMoveTo from 'carbon-icons-svelte/lib/FolderMoveTo.svelte';
import Information from 'carbon-icons-svelte/lib/Information.svelte';
import Meter from 'carbon-icons-svelte/lib/Meter.svelte';
import Play from 'carbon-icons-svelte/lib/Play.svelte';
import Renew from 'carbon-icons-svelte/lib/Renew.svelte';
import Stop from 'carbon-icons-svelte/lib/Stop.svelte';
import TagGroup from 'carbon-icons-svelte/lib/TagGroup.svelte';
import TextCreation from 'carbon-icons-svelte/lib/TextCreation.svelte';
import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
import UpToTop from 'carbon-icons-svelte/lib/UpToTop.svelte';
import { toast } from 'ui-carbon/toast';
import { m } from '#lib/paraglide/messages.js';

/** A Carbon icon: what an `icon` prop takes. */
export type Icon = typeof AnyIcon;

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
	{ action: 'details', label: m.action_details, icon: Information, single: true },
	{ action: 'metadata', label: m.action_metadata, icon: Edit, single: true }
];

export const START: ActionEntry = { action: 'start', label: m.action_start, icon: Play, manage: true };
export const STOP: ActionEntry = { action: 'stop', label: m.action_stop, icon: Stop, manage: true };
export const DELETE: ActionEntry = { action: 'delete', label: m.action_delete, icon: TrashCan, manage: true };

/** The rest of the manage actions, in the groups a menu separates. */
export const MORE_ACTIONS: ActionEntry[][] = [
	[
		{ action: 'force_start', label: m.action_force_start, icon: Flash, manage: true },
		{ action: 'recheck', label: m.action_recheck, icon: Renew, manage: true },
		{ action: 'reannounce', label: m.action_reannounce, icon: Bullhorn, manage: true }
	],
	[
		{ action: 'rename', label: m.action_rename, icon: TextCreation, single: true, manage: true },
		{ action: 'move', label: m.action_move, icon: FolderMoveTo, manage: true },
		{ action: 'qb_category', label: m.action_qb_category, icon: Category, manage: true },
		{ action: 'tags', label: m.action_tags, icon: TagGroup, manage: true },
		{ action: 'limits', label: m.action_limits, icon: Meter, manage: true }
	],
	[
		{ action: 'queue_top', label: m.action_queue_top, icon: UpToTop, manage: true },
		{ action: 'queue_up', label: m.action_queue_up, icon: ArrowUp, manage: true },
		{ action: 'queue_down', label: m.action_queue_down, icon: ArrowDown, manage: true },
		{ action: 'queue_bottom', label: m.action_queue_bottom, icon: DownToBottom, manage: true }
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
