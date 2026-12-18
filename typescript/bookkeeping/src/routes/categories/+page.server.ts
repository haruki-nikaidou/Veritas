import { CategoryServiceDefinition } from 'app-protobuf/bookkeeping/api/category';
import { CategoryKind } from 'app-protobuf/bookkeeping/api/common';
import { attempt, field, invalid, required } from '#lib/server/calls.js';
import { categoryView, valueOf } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/** The family's two category trees. */
export const load: PageServerLoad = async ({ locals }) => {
	const { categories } = await required(locals.grpc.api(CategoryServiceDefinition).listCategories({}));
	return { categories: categories.map(categoryView) };
};

export const actions = {
	/** A top-level category of `kind`, or with `parent_id` a child of it. */
	create: async ({ locals, request }) => {
		const data = await request.formData();
		const parentId = field(data, 'parent_id');
		const kind = valueOf(CategoryKind, field(data, 'kind'));
		if (kind === null && parentId === '') return invalid();
		return attempt(async () => {
			await locals.grpc.api(CategoryServiceDefinition).createCategory({
				kind: kind ?? CategoryKind.UNSPECIFIED,
				parentId: parentId || undefined,
				name: field(data, 'name').trim(),
				icon: field(data, 'icon')
			});
			return { done: 'category_created' as const };
		});
	},

	update: async ({ locals, request }) => {
		const data = await request.formData();
		return attempt(async () => {
			await locals.grpc.api(CategoryServiceDefinition).updateCategory({
				id: field(data, 'id'),
				name: field(data, 'name').trim(),
				icon: field(data, 'icon')
			});
			return { done: 'category_updated' as const };
		});
	},

	/** Delete a category; its transactions become uncategorized. */
	delete: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(CategoryServiceDefinition).deleteCategory({ id });
			return { done: 'category_deleted' as const };
		});
	}
} satisfies Actions;
