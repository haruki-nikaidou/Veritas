import { form, getRequestEvent, query } from '$app/server';
import { CategoryServiceDefinition } from 'app-protobuf/bookkeeping/api/category';
import { CategoryKind } from 'app-protobuf/bookkeeping/api/common';
import { attempt, required } from '#lib/server/calls.js';
import { badValue, field } from '#lib/server/form.js';
import { categoryView, valueOf } from '#lib/server/views.js';

const categories = () => getRequestEvent().locals.grpc.api(CategoryServiceDefinition);

/** The family's two category trees. */
export const categoryList = query(async () => {
	const { categories: listed } = await required(categories().listCategories({}));
	return listed.map(categoryView);
});

/** A top-level category of `kind`, or with `parent_id` a child of it. */
export const createCategory = form(
	'unchecked',
	async (data: { kind: string; parent_id: string; name: string; icon: string }) => {
		const parentId = field(data, 'parent_id');
		const kind = valueOf(CategoryKind, field(data, 'kind'));
		if (kind === null && parentId === '') badValue();
		await attempt(() =>
			categories().createCategory({
				kind: kind ?? CategoryKind.UNSPECIFIED,
				parentId: parentId || undefined,
				name: field(data, 'name').trim(),
				icon: field(data, 'icon')
			})
		);
		return { done: 'category_created' as const };
	}
);

/** Rename the category `updateCategory.for(id)`, or change its icon. */
export const updateCategory = form('unchecked', async (data: { id: string; name: string; icon: string }) => {
	await attempt(() =>
		categories().updateCategory({ id: field(data, 'id'), name: field(data, 'name').trim(), icon: field(data, 'icon') })
	);
	return { done: 'category_updated' as const };
});

/** Delete the category `deleteCategory.for(id)`; its transactions become uncategorized. */
export const deleteCategory = form('unchecked', async (data: { id: string }) => {
	await attempt(() => categories().deleteCategory({ id: field(data, 'id') }));
	return { done: 'category_deleted' as const };
});
