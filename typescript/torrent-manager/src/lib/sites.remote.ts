import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { SiteAccountServiceDefinition } from 'app-protobuf/torrent/api/site_account';
import { SiteSubtitleServiceDefinition } from 'app-protobuf/torrent/api/site_subtitle';
import { SiteTrackerServiceDefinition } from 'app-protobuf/torrent/api/site_tracker';
import { formErrorMessage } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { attempt, formErrorOf, required } from '#lib/server/calls.js';
import { field } from '#lib/server/form.js';
import type {
	Asked,
	DownloadPreviewView,
	Found,
	SiteSubtitleView,
	SiteTorrentView,
	SiteView
} from '#lib/sites.js';

/**
 * The private sites: the family's accounts there, searching them and
 * downloading from them. SiteAccountService, SiteTrackerService and
 * SiteSubtitleService check every call. A site is asked one request at a
 * time, so an answer can take a minute.
 */

const grpc = () => getRequestEvent().locals.grpc;

/** The answer of a site, or why there is none; a member who may not ask gets a 403. */
async function asked<T>(call: Promise<T>): Promise<Asked<T>> {
	try {
		return { value: await call, unavailable: null };
	} catch (e) {
		const failure = formErrorOf(e);
		if (failure === null) throw e;
		if (failure.error === 'denied') error(403, m.error_denied());
		return { value: null, unavailable: formErrorMessage(failure) };
	}
}

interface Search {
	site: string;
	/** Empty: everything, the newest first. */
	keywords: string;
	/** The first page is 0. */
	page: number;
}

/** The search a query was called with; anything else is a bad request. */
function searchOf(arg: unknown): Search {
	const { site, keywords, page } = (arg ?? {}) as Partial<Record<keyof Search, unknown>>;
	if (typeof site !== 'string' || typeof keywords !== 'string' || !isPage(page)) error(400, 'Bad request');
	return { site, keywords, page };
}

function isPage(value: unknown): value is number {
	return typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= 0xffff_ffff;
}

/** Every site Veritas knows, with an account or not. */
export const sites = query(async (): Promise<SiteView[]> => {
	const { sites } = await required(grpc().api(SiteAccountServiceDefinition).listSites({}));
	return sites.map(({ id, name, configured, offersSubtitles }) => ({ id, name, configured, offersSubtitles }));
});

/** Set what signs in at a site. The underscore keeps `_secret` out of a refused form's answer. */
export const setSiteAccount = form('unchecked', async (data: { site: string; _secret: string }) => {
	await attempt(() =>
		grpc()
			.api(SiteAccountServiceDefinition)
			.setSiteAccount({ site: field(data, 'site'), secret: field(data, '_secret') })
	);
	return { done: 'site_account_set' as const };
});

export const removeSiteAccount = form('unchecked', async (data: { site: string }) => {
	await attempt(() => grpc().api(SiteAccountServiceDefinition).removeSiteAccount({ site: field(data, 'site') }));
	return { done: 'site_account_removed' as const };
});

/** One page of the torrents a tracker has for a search. */
export const searchSiteTorrents = query(
	'unchecked',
	async (arg: Search): Promise<Asked<Found<SiteTorrentView>>> => {
		const search = searchOf(arg);
		const answer = await asked(grpc().api(SiteTrackerServiceDefinition).searchSiteTorrents(search));
		if (answer.value === null) return answer;
		const { torrents, lastPage } = answer.value;
		const items = torrents.map((torrent) => ({
			...torrent,
			sizeBytes: Number(torrent.sizeBytes),
			countedBytes: Number(torrent.countedBytes)
		}));
		return { value: { items, lastPage }, unavailable: null };
	}
);

/** What downloading a torrent, `countedBytes` of which count, does to the site's account. */
export const previewSiteDownload = query(
	'unchecked',
	async (arg: { site: string; torrentId: string; countedBytes: number }): Promise<Asked<DownloadPreviewView>> => {
		const { site, torrentId, countedBytes } = arg ?? {};
		if (
			typeof site !== 'string' ||
			typeof torrentId !== 'string' ||
			!Number.isSafeInteger(countedBytes) ||
			countedBytes < 0
		) {
			error(400, 'Bad request');
		}
		const answer = await asked(
			grpc()
				.api(SiteTrackerServiceDefinition)
				.previewSiteDownload({ site, torrentId, countedBytes: BigInt(countedBytes) })
		);
		if (answer.value === null) return answer;
		const preview = answer.value;
		return {
			value: {
				uploadedBytes: Number(preview.uploadedBytes),
				downloadedBytes: Number(preview.downloadedBytes),
				ratio: preview.ratio ?? null,
				ratioAfter: preview.ratioAfter ?? null,
				fallsBelow: preview.fallsBelow ?? null,
				u2: preview.u2
					? {
							ucoin: preview.u2.ucoin,
							freeDayCost: preview.u2.freeDayCost ?? null,
							magicUrl: preview.u2.magicUrl
						}
					: null
			},
			unavailable: null
		};
	}
);

/** Download a tracker's torrent with qBittorrent, as qBittorrent adds torrents by default. */
export const downloadSiteTorrent = form('unchecked', async (data: { site: string; torrent_id: string }) => {
	await attempt(() =>
		grpc()
			.api(SiteTrackerServiceDefinition)
			.downloadSiteTorrent({ site: field(data, 'site'), torrentId: field(data, 'torrent_id') })
	);
	return { done: 'site_download' as const };
});

/** One page of the subtitles a site has for a search. */
export const searchSiteSubtitles = query(
	'unchecked',
	async (arg: Search): Promise<Asked<Found<SiteSubtitleView>>> => {
		const search = searchOf(arg);
		const answer = await asked(grpc().api(SiteSubtitleServiceDefinition).searchSiteSubtitles(search));
		if (answer.value === null) return answer;
		const { subtitles, lastPage } = answer.value;
		const items = subtitles.map((subtitle) => ({ ...subtitle, sizeBytes: Number(subtitle.sizeBytes) }));
		return { value: { items, lastPage }, unavailable: null };
	}
);
