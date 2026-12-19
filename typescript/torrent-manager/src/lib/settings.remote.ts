import { error } from '@sveltejs/kit';
import { command, form, getRequestEvent, query } from '$app/server';
import { QbittorrentServiceDefinition } from 'app-protobuf/torrent/api/qbittorrent';
import { SourceServiceDefinition } from 'app-protobuf/torrent/api/source';
import { TorrentServiceDefinition } from 'app-protobuf/torrent/api/torrent';
import { formErrorMessage } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import type { PreferenceName, PreferencesView } from '#lib/preferences.js';
import { attempt, formErrorOf, required } from '#lib/server/calls.js';
import { field, refuse } from '#lib/server/form.js';
import { preferencesOf, preferencesView } from '#lib/server/preferences.js';

/**
 * qBittorrent's preferences and the known sources, for the Settings page.
 * QbittorrentService and SourceService check every call: changing them
 * takes `torrents.manage`.
 */

const grpc = () => getRequestEvent().locals.grpc;

/** A host name as SourceService takes it, once lowercased: no scheme, port or path. */
const HOST = /^[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?$/;

/** The hosts a member with only `torrents.add` may add torrents from. */
export const knownSources = query(async (): Promise<string[]> => {
	const { hosts } = await required(grpc().api(SourceServiceDefinition).getKnownSources({}));
	return hosts;
});

/**
 * qBittorrent's preferences and whether its alternative speed limits are
 * on, for a member who may change them: anyone else gets a 403.
 * qBittorrent is asked through the agent: while that fails, `preferences`
 * is `null` and `unavailable` says why.
 */
export const qbittorrentSettings = query(async () => {
	const clients = grpc();
	try {
		const [{ preferences }, { transfer }] = await Promise.all([
			clients.api(QbittorrentServiceDefinition).getPreferences({}),
			clients.api(TorrentServiceDefinition).listTorrents({})
		]);
		return {
			preferences: preferencesView(preferences) as PreferencesView | null,
			altSpeedEnabled: transfer?.altSpeedEnabled ?? false,
			unavailable: null as string | null
		};
	} catch (e) {
		const failure = formErrorOf(e);
		if (failure === null) throw e;
		if (failure.error === 'denied') error(403, m.error_denied());
		return { preferences: null, altSpeedEnabled: false, unavailable: formErrorMessage(failure) };
	}
});

/**
 * Change the qBittorrent preferences the form has fields for; the rest
 * stay. Each tab of the page is its own form, `setPreferences.for(tab)`.
 */
export const setPreferences = form('unchecked', async (data: Record<PreferenceName, string>) => {
	const preferences = preferencesOf(data) ?? refuse({ error: 'invalid' });
	await attempt(() => grpc().api(QbittorrentServiceDefinition).setPreferences({ preferences }));
	return { done: 'preferences_saved' as const };
});

/** Turn qBittorrent's alternative speed limits on or off. */
export const setAltSpeed = command('unchecked', async (enabled: boolean) => {
	if (typeof enabled !== 'boolean') error(400, 'Bad request');
	await required(
		grpc()
			.api(TorrentServiceDefinition)
			.manageTorrents({ action: { infoHashes: [], setAltSpeed: enabled } })
	);
});

/** The known hosts once `change` is applied to them. */
async function changeSources(change: (hosts: string[]) => string[]) {
	const sources = grpc().api(SourceServiceDefinition);
	const { hosts } = await sources.getKnownSources({});
	await sources.setKnownSources({ hosts: change(hosts) });
}

/** Add `host` to the known sources. */
export const addSource = form('unchecked', async (data: { host: string }) => {
	const host = field(data, 'host').trim().toLowerCase();
	if (!HOST.test(host)) refuse({ error: 'invalid', detail: m.sources_invalid() });
	await attempt(() => changeSources((hosts) => [...hosts, host]));
	return { done: 'source_added' as const };
});

/** Remove `host` from the known sources: the host of the button the form was submitted with. */
export const removeSource = form('unchecked', async (data: { host: string }) => {
	const host = field(data, 'host');
	await attempt(() => changeSources((hosts) => hosts.filter((known) => known !== host)));
	return { done: 'source_removed' as const };
});
