import { CategoryServiceDefinition } from 'app-protobuf/torrent/api/category';
import { attempt, field, required } from '#lib/server/calls.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * What members file torrents under: the categories. Every member may see
 * them; changing them takes `torrents.manage`, which CategoryService checks
 * on every change.
 */
export const load: PageServerLoad = async ({ locals }) => {
	const { categories } = await required(locals.grpc.api(CategoryServiceDefinition).listCategories({}));
	return { categories: categories.map(({ id, name }) => ({ id, name })) };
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
	}
} satisfies Actions;
