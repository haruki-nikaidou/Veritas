import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { SearchProvider, SearchServiceDefinition } from 'app-protobuf/home_agent/api/search';
import { m } from '#lib/paraglide/messages.js';
import { access } from '#lib/server/access.js';
import { attempt, required } from '#lib/server/calls.js';
import { badValue, field, optional } from '#lib/server/form.js';

const searchService = () => getRequestEvent().locals.grpc.api(SearchServiceDefinition);

/** The web search backend; SearchService takes `ai_agent.manage` for every call. */
export const searchBackend = query(async () => {
	if (!(await access(getRequestEvent().locals)).manage) error(403, m.error_denied());
	const backend = await required(searchService().getSearchBackend({}));
	const provider =
		!backend.configured
			? ''
			: backend.provider === SearchProvider.SEARXNG
				? 'searxng'
				: backend.provider === SearchProvider.BRAVE
					? 'brave'
					: '';
	return { provider, baseUrl: backend.baseUrl, hasApiKey: backend.hasApiKey } as const;
});

/**
 * Set the search backend: SearXNG at `base_url`, or Brave with `api_key`
 * (empty: keep the stored key). No provider turns web search off.
 */
export const saveSearchBackend = form(
	'unchecked',
	async (data: { provider: string; base_url: string; api_key: string }) => {
		const provider = field(data, 'provider');
		if (provider === '') {
			await attempt(() => searchService().deleteSearchBackend({}));
		} else if (provider === 'searxng') {
			const baseUrl = optional(data, 'base_url') ?? badValue(m.settings_base_url_required());
			await attempt(() => searchService().setSearchBackend({ provider: SearchProvider.SEARXNG, baseUrl }));
		} else if (provider === 'brave') {
			const apiKey = optional(data, 'api_key');
			await attempt(() => searchService().setSearchBackend({ provider: SearchProvider.BRAVE, apiKey }));
		} else {
			badValue();
		}
		return { done: 'search_saved' as const };
	}
);
