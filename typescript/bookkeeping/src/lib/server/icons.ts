/**
 * The Iconify icon sets members choose icons from, bundled with the app and
 * served by it (`/icons/<prefix>/<name>.svg`): no request leaves for a
 * third party.
 */
import simpleIcons from '@iconify-json/simple-icons/icons.json';
import tabler from '@iconify-json/tabler/icons.json';
import type { IconifyJSON } from '@iconify/types';
import { getIconData, iconToHTML, iconToSVG, replaceIDs } from '@iconify/utils';

const SETS: Partial<Record<string, IconifyJSON>> = {
	tabler: tabler as IconifyJSON,
	'simple-icons': simpleIcons as IconifyJSON
};

/** What the icon picker offers before anything is searched for. */
const SUGGESTED = [
	'shopping-cart', 'tools-kitchen-2', 'coffee', 'beer', 'home', 'bolt', 'droplet', 'flame', 'wifi', 'phone',
	'car', 'bus', 'train', 'plane', 'gas-station', 'shirt', 'heart', 'pill', 'stethoscope', 'school', 'book',
	'device-gamepad-2', 'movie', 'music', 'gift', 'paw', 'baby-carriage', 'barbell', 'beach', 'cash', 'coin',
	'credit-card', 'building-bank', 'briefcase', 'chart-line', 'receipt', 'tool', 'sofa', 'scissors', 'world', 'dots'
];

const SEARCH_LIMIT = 60;

/** Every icon name of a set, aliases included, computed once per set. */
const names = new Map<string, string[]>();

function namesOf(prefix: string, set: IconifyJSON): string[] {
	let list = names.get(prefix);
	if (list === undefined) {
		list = [...Object.keys(set.icons), ...Object.keys(set.aliases ?? {})].sort();
		names.set(prefix, list);
	}
	return list;
}

/** The SVG document of an icon; `null` for an unknown set or name. */
export function iconSvg(prefix: string, name: string): string | null {
	const set = SETS[prefix];
	const data = set === undefined ? null : getIconData(set, name);
	if (data === null) return null;
	const svg = iconToSVG(data, { height: 'auto' });
	return iconToHTML(replaceIDs(svg.body), svg.attributes);
}

/** Whether `icon` (`prefix:name`) is in a bundled set. */
export function iconExists(icon: string): boolean {
	const [prefix, name] = icon.split(':');
	const set = SETS[prefix];
	return set !== undefined && name !== undefined && getIconData(set, name) !== null;
}

/** The names of a set's icons containing `query`, at most 60; the suggestions for an empty query. */
export function searchIcons(prefix: string, query: string): string[] {
	const set = SETS[prefix];
	if (set === undefined) return [];
	const needle = query.trim().toLowerCase();
	if (needle === '') return SUGGESTED.filter((name) => getIconData(set, name) !== null);
	const found: string[] = [];
	for (const name of namesOf(prefix, set)) {
		if (!name.includes(needle)) continue;
		found.push(name);
		if (found.length === SEARCH_LIMIT) break;
	}
	return found;
}
