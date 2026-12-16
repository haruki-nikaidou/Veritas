import { error } from '@sveltejs/kit';
import { QbittorrentServiceDefinition } from 'app-protobuf/torrent/api/qbittorrent';
import { SourceServiceDefinition } from 'app-protobuf/torrent/api/source';
import { TorrentServiceDefinition } from 'app-protobuf/torrent/api/torrent';
import { ClientError, Status } from 'grpc-client';
import { formErrorMessage } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import type { PreferencesView } from '#lib/preferences.js';
import { attempt, field, invalid, refused, required } from '#lib/server/calls.js';
import { preferencesOf, preferencesView } from '#lib/server/preferences.js';
import type { Actions, PageServerLoad } from './$types';

/** A host name as SourceService takes it, once lowercased: no scheme, port or path. */
const HOST = /^[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?$/;

/**
 * qBittorrent's preferences and the known sources, for a member who may
 * change them. The check is for the reader: QbittorrentService and
 * SourceService make their own on every call. qBittorrent is asked through
 * the agent: while that fails, `preferences` is `null` and `unavailable`
 * says why, and the known sources still show.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { can } = await parent();
	if (!can.manage) error(403, m.error_denied());
	const [{ hosts }, qbittorrent] = await Promise.all([
		required(locals.grpc.api(SourceServiceDefinition).getKnownSources({})),
		Promise.all([
			locals.grpc.api(QbittorrentServiceDefinition).getPreferences({}),
			locals.grpc.api(TorrentServiceDefinition).listTorrents({})
		]).then(
			([{ preferences }, { transfer }]) => ({
				preferences: preferencesView(preferences),
				altSpeedEnabled: transfer?.altSpeedEnabled ?? false,
				unavailable: null
			}),
			(e: unknown) => {
				if (!(e instanceof ClientError) || e.code === Status.PERMISSION_DENIED) throw e;
				return {
					preferences: null as PreferencesView | null,
					altSpeedEnabled: false,
					unavailable: formErrorMessage(refused(e).data)
				};
			}
		)
	]);
	return { hosts, ...qbittorrent };
};

/** The known hosts once `change` is applied to them. */
async function changeSources(locals: App.Locals, change: (hosts: string[]) => string[]) {
	const sources = locals.grpc.api(SourceServiceDefinition);
	const { hosts } = await sources.getKnownSources({});
	await sources.setKnownSources({ hosts: change(hosts) });
}

export const actions = {
	/** Change the qBittorrent preferences the form has fields for; the rest stay. */
	setPreferences: async ({ locals, request }) => {
		const preferences = preferencesOf(await request.formData());
		if (preferences === null) return invalid();
		return attempt(async () => {
			await locals.grpc.api(QbittorrentServiceDefinition).setPreferences({ preferences });
			return { done: 'preferences_saved' as const };
		});
	},

	/** Turn qBittorrent's alternative speed limits on (`value=true`) or off. */
	setAltSpeed: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			await locals.grpc
				.api(TorrentServiceDefinition)
				.manageTorrents({ action: { infoHashes: [], setAltSpeed: field(data, 'value') === 'true' } });
			return { done: 'alt_speed' as const };
		});
	},

	/** Add `host` to the known sources. */
	addSource: async ({ locals, request }) => {
		const host = field(await request.formData(), 'host').trim().toLowerCase();
		if (!HOST.test(host)) return invalid(m.sources_invalid());
		return attempt(async () => {
			await changeSources(locals, (hosts) => [...hosts, host]);
			return { done: 'source_added' as const };
		});
	},

	/** Remove `host` from the known sources. */
	removeSource: async ({ locals, request }) => {
		const host = field(await request.formData(), 'host');
		return attempt(async () => {
			await changeSources(locals, (hosts) => hosts.filter((known) => known !== host));
			return { done: 'source_removed' as const };
		});
	}
} satisfies Actions;
