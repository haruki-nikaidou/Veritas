/** qBittorrent's preferences between `QbPreferences` and the Settings page (`#lib/preferences.js`). */
import {
	ContentLayout,
	Encryption,
	PeerProtocol,
	ShareLimitAction,
	type QbPreferences
} from 'app-protobuf/torrent/api/common';
import {
	CHOICES,
	PREFERENCE_KINDS,
	type PreferenceKind,
	type PreferenceName,
	type PreferencesView
} from '#lib/preferences.js';
import { field, limitOf } from '#lib/server/form.js';

const ENUMS: Record<keyof typeof CHOICES, Record<string, number | string>> = {
	content_layout: ContentLayout,
	peer_protocol: PeerProtocol,
	encryption: Encryption,
	share_limit_action: ShareLimitAction
};

const ENTRIES = Object.entries(PREFERENCE_KINDS) as [PreferenceName, PreferenceKind][];

/** The proto field of a form field: `save_path` is `savePath`. */
function protoKey(name: PreferenceName): keyof QbPreferences {
	return name.replace(/_(\w)/g, (_, letter: string) => letter.toUpperCase()) as keyof QbPreferences;
}

function isChoice(kind: PreferenceKind): kind is keyof typeof CHOICES {
	return kind in CHOICES;
}

/** What qBittorrent reported, as plain data; a choice this build does not know is left out. */
export function preferencesView(preferences: QbPreferences | undefined): PreferencesView {
	const view: Record<string, unknown> = {};
	if (preferences === undefined) return view;
	for (const [name, kind] of ENTRIES) {
		const value = preferences[protoKey(name)];
		if (value === undefined) continue;
		if (isChoice(kind)) {
			const label = ENUMS[kind][value as number];
			if ((CHOICES[kind] as readonly unknown[]).includes(label)) view[name] = label;
		} else {
			view[name] = typeof value === 'bigint' ? Number(value) : value;
		}
	}
	return view as PreferencesView;
}

/**
 * The preferences a Settings form posts: only the fields it has, so the
 * rest stay. `null` when a field is not a value of its kind;
 * QbittorrentService checks the ranges.
 */
export function preferencesOf(data: Partial<Record<PreferenceName, unknown>>): QbPreferences | null {
	const preferences: Record<string, unknown> = {};
	for (const [name, kind] of ENTRIES) {
		if (data[name] === undefined) continue;
		const text = field(data, name).trim();
		let value: unknown = null;
		switch (kind) {
			case 'path':
				value = text;
				break;
			case 'lines':
				value = text
					.split(/\r?\n/)
					.map((line) => line.trim())
					.filter((line) => line !== '')
					.join('\n');
				break;
			case 'bool':
				value = text === 'true' ? true : text === 'false' ? false : null;
				break;
			case 'count':
				value = text === '' ? -1 : Number(text);
				break;
			case 'port':
				value = text === '' ? null : Number(text);
				break;
			// A share limit left empty is not sent: turning it on without one is refused.
			case 'minutes':
			case 'ratio':
				if (text === '') continue;
				value = Number(text);
				break;
			case 'speed':
				value = limitOf(data, name);
				break;
			default:
				value = (CHOICES[kind] as readonly string[]).includes(text) ? ENUMS[kind][text] : null;
		}
		const integral = kind === 'count' || kind === 'port' || kind === 'minutes';
		if (value === null || (typeof value === 'number' && !(integral ? Number.isInteger(value) : Number.isFinite(value)))) {
			return null;
		}
		preferences[protoKey(name)] = value;
	}
	return preferences as QbPreferences;
}
