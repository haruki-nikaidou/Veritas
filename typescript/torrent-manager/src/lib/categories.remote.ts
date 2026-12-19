import { form, getRequestEvent, query } from '$app/server';
import { CategoryServiceDefinition } from 'app-protobuf/torrent/api/category';
import { attempt, required } from '#lib/server/calls.js';
import { field } from '#lib/server/form.js';
import type { CategoryView } from '#lib/torrents.js';

/**
 * What members file torrents under: the categories. Every member may see
 * them; changing them takes `torrents.manage`, which CategoryService checks
 * on every change.
 */

const service = () => getRequestEvent().locals.grpc.api(CategoryServiceDefinition);

/** Every category. */
export const categories = query(async (): Promise<CategoryView[]> => {
	const { categories } = await required(service().listCategories({}));
	return categories.map(({ id, name }) => ({ id, name }));
});

export const createCategory = form('unchecked', async (data: { name: string }) => {
	await attempt(() => service().createCategory({ name: field(data, 'name').trim() }));
	return { done: 'category_created' as const };
});

/** Rename a category, `renameCategory.for(id)`. */
export const renameCategory = form('unchecked', async (data: { id: string; name: string }) => {
	await attempt(() => service().renameCategory({ id: field(data, 'id'), name: field(data, 'name').trim() }));
	return { done: 'category_renamed' as const };
});

/** Delete a category, `deleteCategory.for(id)`; its torrents become uncategorized. */
export const deleteCategory = form('unchecked', async (data: { id: string }) => {
	await attempt(() => service().deleteCategory({ id: field(data, 'id') }));
	return { done: 'category_deleted' as const };
});
