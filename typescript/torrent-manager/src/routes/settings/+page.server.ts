import { error } from '@sveltejs/kit';
import { CategoryServiceDefinition } from 'app-protobuf/torrent/api/category';
import { SourceServiceDefinition } from 'app-protobuf/torrent/api/source';
import { m } from '#lib/paraglide/messages.js';
import { attempt, field, required } from '#lib/server/calls.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The categories and the known sources, for a member who may change them.
 * The check is for the reader: CategoryService and SourceService make their
 * own on every change.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { can } = await parent();
	if (!can.manage) error(403, m.error_denied());
	const [{ categories }, { hosts }] = await Promise.all([
		required(locals.grpc.api(CategoryServiceDefinition).listCategories({})),
		required(locals.grpc.api(SourceServiceDefinition).getKnownSources({}))
	]);
	return { categories: categories.map(({ id, name }) => ({ id, name })), hosts };
};

export const actions = {
	createCategory: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			await locals.grpc.api(CategoryServiceDefinition).createCategory({ name: field(data, 'name').trim() });
			return { done: 'category_created' as const };
		});
	},

	renameCategory: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			await locals.grpc
				.api(CategoryServiceDefinition)
				.renameCategory({ id: field(data, 'id'), name: field(data, 'name').trim() });
			return { done: 'category_renamed' as const };
		});
	},

	/** Delete a category; its torrents become uncategorized. */
	deleteCategory: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			await locals.grpc.api(CategoryServiceDefinition).deleteCategory({ id: field(data, 'id') });
			return { done: 'category_deleted' as const };
		});
	},

	/** Replace the known sources: `hosts` holds one host per line. */
	setSources: async ({ locals, request }) => {
		const data = await request.formData();
		const hosts = field(data, 'hosts')
			.split('\n')
			.map((host) => host.trim())
			.filter((host) => host !== '');
		return attempt(async () => {
			await locals.grpc.api(SourceServiceDefinition).setKnownSources({ hosts });
			return { done: 'sources_saved' as const };
		});
	}
} satisfies Actions;
