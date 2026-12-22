import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { MetadataProvider, MetadataServiceDefinition } from 'app-protobuf/stream/api/metadata';
import { attempt, required } from '#lib/server/calls.js';
import { checked, count, field, optional, refuse } from '#lib/server/form.js';
import {
	candidateView,
	matchStateView,
	metadataApiView,
	present,
	titleMatchView,
	titleView
} from '#lib/server/views.js';
import type {
	CandidateView,
	MatchStateView,
	MetadataApiView,
	ProviderView,
	TitleMatchView,
	TitleView
} from '#lib/stream.js';

/**
 * The titles' metadata at AniDB and TMDB, and the settings of both.
 * MetadataService takes `stream.manage` for every call.
 */

const metadata = () => getRequestEvent().locals.grpc.api(MetadataServiceDefinition);

/** The highest client version app-server takes. */
const MAX_CLIENT_VERSION = 9999;

/** The provider named `name`; `null` for any other text. */
function providerOf(name: unknown): MetadataProvider | null {
	switch (name) {
		case 'anidb':
			return MetadataProvider.ANIDB;
		case 'tmdb':
			return MetadataProvider.TMDB;
		default:
			return null;
	}
}

/** The providers' settings, without TMDB's token. */
export const metadataApi = query(async (): Promise<MetadataApiView> =>
	metadataApiView(await required(metadata().getMetadataApi({})))
);

/**
 * Save the providers' settings; app-server tries a new TMDB token first, and
 * an empty one keeps the stored one. The token's field starts with `_`, so a
 * refused form never sends it back.
 */
export const setMetadataApi = form(
	'unchecked',
	async (data: {
		anidb_client: string;
		anidb_client_version: number;
		tmdb_enabled: boolean;
		_tmdb_token: string;
		language: string;
	}) => {
		await attempt(() =>
			metadata().setMetadataApi({
				anidbClient: field(data, 'anidb_client').trim(),
				anidbClientVersion: count(data, 'anidb_client_version', MAX_CLIENT_VERSION),
				tmdbEnabled: checked(data, 'tmdb_enabled'),
				tmdbToken: optional(data, '_tmdb_token'),
				language: field(data, 'language').trim()
			})
		);
		return { done: 'metadata_saved' as const };
	}
);

/** The titles without a match that could have one, the oldest first. */
export const waiting = query(async (): Promise<{ title: TitleView; state: MatchStateView }[]> => {
	const { titles } = await required(metadata().listWaiting({}));
	return titles.map(({ title, state }) => ({ title: titleView(present(title)), state: matchStateView(state) }));
});

/** How a title stands with the providers. */
export const titleMatch = query('unchecked', async (titleId: string): Promise<TitleMatchView> => {
	if (typeof titleId !== 'string') error(400, 'Bad request');
	return titleMatchView(await required(metadata().getTitleMatch({ titleId })));
});

/** The entries of a provider with a name like `query`. */
export const searchMetadata = query(
	'unchecked',
	async (search: { provider: ProviderView; query: string }): Promise<CandidateView[]> => {
		const provider = providerOf(search?.provider);
		if (provider === null || typeof search.query !== 'string') error(400, 'Bad request');
		const { candidates } = await required(metadata().searchMetadata({ provider, query: search.query }));
		return candidates.map(candidateView);
	}
);

/** Link a title to a provider's entry, `linkTitle.for(reference)`; linking again takes its data anew. */
export const linkTitle = form(
	'unchecked',
	async (data: { title_id: string; provider: string; reference: string }) => {
		const provider = providerOf(field(data, 'provider'));
		if (provider === null) refuse({ error: 'invalid' });
		await attempt(() =>
			metadata().linkTitle({ titleId: field(data, 'title_id'), provider, reference: field(data, 'reference') })
		);
		return { done: 'title_linked' as const };
	}
);

/** Remove a title's link, or say that no provider has it: app-server stops looking. */
export const unlinkTitle = form('unchecked', async (data: { title_id: string }) => {
	await attempt(() => metadata().unlinkTitle({ titleId: field(data, 'title_id') }));
	return { done: 'title_unlinked' as const };
});

/** Let app-server look for an unlinked title again. */
export const requeueTitle = form('unchecked', async (data: { title_id: string }) => {
	await attempt(() => metadata().requeueTitle({ titleId: field(data, 'title_id') }));
	return { done: 'title_requeued' as const };
});
