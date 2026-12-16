/**
 * The columns of the torrent list, and the layout a member gives them: which
 * show, in which order, and how wide. LayoutService keeps the layout per
 * member; it only bounds it, the names are this app's.
 */
import { m } from '#lib/paraglide/messages.js';
import type { SortKey } from '#lib/sort.js';

/** A column is named by the key it sorts by. */
export type ColumnKey = SortKey;

export interface Column {
	key: ColumnKey;
	label: () => string;
	/** CSS pixels, until the member drags it. */
	width: number;
	/** Right-aligned figures. */
	numeric?: true;
}

/** Every column, in the order the column menu lists them. */
export const COLUMNS: readonly Column[] = [
	{ key: 'name', label: m.column_name, width: 320 },
	{ key: 'size', label: m.column_size, width: 96, numeric: true },
	{ key: 'total_size', label: m.column_total_size, width: 96, numeric: true },
	{ key: 'progress', label: m.column_progress, width: 160 },
	{ key: 'state', label: m.column_status, width: 140 },
	{ key: 'seeds', label: m.column_seeds, width: 88, numeric: true },
	{ key: 'peers', label: m.column_peers, width: 88, numeric: true },
	{ key: 'down', label: m.column_down, width: 104, numeric: true },
	{ key: 'up', label: m.column_up, width: 104, numeric: true },
	{ key: 'eta', label: m.column_eta, width: 96, numeric: true },
	{ key: 'ratio', label: m.column_ratio, width: 72, numeric: true },
	{ key: 'category', label: m.column_category, width: 128 },
	{ key: 'qb_category', label: m.column_qb_category, width: 128 },
	{ key: 'tags', label: m.column_tags, width: 144 },
	{ key: 'added', label: m.column_added, width: 168 },
	{ key: 'completed', label: m.column_completed, width: 168 },
	{ key: 'last_activity', label: m.column_last_activity, width: 168 },
	{ key: 'downloaded', label: m.column_downloaded, width: 104, numeric: true },
	{ key: 'uploaded', label: m.column_uploaded, width: 104, numeric: true },
	{ key: 'remaining', label: m.column_remaining, width: 104, numeric: true },
	{ key: 'availability', label: m.column_availability, width: 96, numeric: true },
	{ key: 'down_limit', label: m.column_down_limit, width: 112, numeric: true },
	{ key: 'up_limit', label: m.column_up_limit, width: 112, numeric: true },
	{ key: 'queue', label: m.column_queue, width: 72, numeric: true },
	{ key: 'save_path', label: m.column_save_path, width: 220 },
	{ key: 'tracker', label: m.column_tracker, width: 220 }
];

const BY_KEY = new Map(COLUMNS.map((column) => [column.key, column]));

/** A column narrower than this cannot be read; LayoutService takes 32 to 4000. */
export const MIN_WIDTH = 48;
export const MAX_WIDTH = 4000;

/** What a member sees before choosing. */
export const DEFAULT_COLUMNS: readonly ColumnKey[] = [
	'name',
	'size',
	'progress',
	'state',
	'seeds',
	'peers',
	'down',
	'up',
	'eta',
	'ratio',
	'category',
	'added'
];

export interface Layout {
	/** The columns shown, in order; never empty. */
	columns: ColumnKey[];
	/** The widths the member dragged to; the others have their column's. */
	widths: Partial<Record<ColumnKey, number>>;
}

export function defaultLayout(): Layout {
	return { columns: [...DEFAULT_COLUMNS], widths: {} };
}

/**
 * The layout LayoutService kept, as far as this build knows its columns: a
 * key it does not know (a column since removed) is dropped, and with no
 * column left the default shows. `null`: none kept.
 */
export function layoutOf(saved: { columns: string[]; widths: Record<string, number> } | null): Layout {
	if (saved === null) return defaultLayout();
	const columns = saved.columns.flatMap((key) => BY_KEY.get(key as ColumnKey)?.key ?? []);
	if (columns.length === 0) return defaultLayout();
	const widths: Layout['widths'] = {};
	for (const [key, width] of Object.entries(saved.widths)) {
		const column = BY_KEY.get(key as ColumnKey);
		if (column !== undefined) widths[column.key] = clampWidth(width);
	}
	return { columns, widths };
}

export function clampWidth(width: number): number {
	return Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width)));
}

/** The width `key` shows at under `layout`. */
export function widthOf(layout: Layout, key: ColumnKey): number {
	return layout.widths[key] ?? BY_KEY.get(key)?.width ?? MIN_WIDTH;
}

/** The columns `layout` shows, in its order. */
export function shownColumns(layout: Layout): Column[] {
	return layout.columns.flatMap((key) => BY_KEY.get(key) ?? []);
}

/**
 * `layout` with `key` shown or hidden. A column shown again takes its place
 * in {@link COLUMNS}' order among the shown ones; the last shown one cannot
 * be hidden.
 */
export function toggleColumn(layout: Layout, key: ColumnKey, shown: boolean): Layout {
	if (!shown) {
		const columns = layout.columns.filter((column) => column !== key);
		return columns.length === 0 ? layout : { ...layout, columns };
	}
	if (layout.columns.includes(key)) return layout;
	const rank = (column: ColumnKey) => COLUMNS.findIndex((entry) => entry.key === column);
	const at = layout.columns.findIndex((column) => rank(column) > rank(key));
	const columns = [...layout.columns];
	columns.splice(at === -1 ? columns.length : at, 0, key);
	return { ...layout, columns };
}
