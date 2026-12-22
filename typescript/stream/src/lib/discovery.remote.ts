import { error } from '@sveltejs/kit';
import { getRequestEvent, query } from '$app/server';
import { DiscoveryServiceDefinition } from 'app-protobuf/stream/api/discovery';
import { required } from '#lib/server/calls.js';
import { continueView, historyEntryView, titleView } from '#lib/server/views.js';
import type { ContinueView, HistoryEntryView, TitleView } from '#lib/stream.js';

/**
 * What the member may want to watch, what they watched, and searching the
 * library. DiscoveryService takes `stream.base` for every call.
 */

const discovery = () => getRequestEvent().locals.grpc.api(DiscoveryServiceDefinition);

/** The first page's rows: titles to go on with, new ones, and ones like those watched. */
export const explore = query(
	async (): Promise<{ continueWatching: ContinueView[]; justAdded: TitleView[]; similar: TitleView[] }> => {
		const reply = await required(discovery().getExplore({}));
		return {
			continueWatching: reply.continueWatching.map(continueView),
			justAdded: reply.justAdded.map(titleView),
			similar: reply.similar.map(titleView)
		};
	}
);

/** Every title the member watched, the last watched first. */
export const history = query(async (): Promise<HistoryEntryView[]> => {
	const { entries } = await required(discovery().listHistory({}));
	return entries.map(historyEntryView);
});

/** The titles a text finds: by name, category, tag or another name of theirs. */
export const search = query('unchecked', async (text: string): Promise<TitleView[]> => {
	if (typeof text !== 'string') error(400, 'Bad request');
	const { titles } = await required(discovery().searchTitles({ query: text }));
	return titles.map(titleView);
});
