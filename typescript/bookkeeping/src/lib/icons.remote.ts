import { error } from '@sveltejs/kit';
import { query } from '$app/server';
import { searchIcons as search } from '#lib/server/icons.js';

/** The `tabler` icon names containing `query`; suggestions for an empty one. */
export const searchIcons = query('unchecked', async (arg: { prefix: string; query: string }): Promise<string[]> => {
	const { prefix, query } = arg ?? {};
	if (prefix !== 'tabler' || typeof query !== 'string' || query.length > 64) error(400, 'Bad request');
	return search(prefix, query);
});
