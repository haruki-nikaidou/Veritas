import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { InboxServiceDefinition } from 'app-protobuf/notification/api/inbox';
import { Category, PreferenceServiceDefinition } from 'app-protobuf/notification/api/preference';
import { PAGE_SIZE, attempt, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';

/** The signed-in member's notices: its inbox and where each kind of notice goes. */

const CATEGORIES = {
	[Category.SECURITY]: 'security',
	[Category.MEMBERSHIP]: 'membership',
	[Category.ADMINISTRATION]: 'administration'
} as const satisfies Partial<Record<Category, string>>;

const CATEGORY_OF = new Map(
	Object.entries(CATEGORIES).map(([category, name]): [string, Category] => [name, Number(category)])
);

/** A preference as its select holds it: unset is each kind's default. */
type Setting = 'default' | 'on' | 'off';

function settingOf(enabled: boolean | undefined): Setting {
	if (enabled === undefined) return 'default';
	return enabled ? 'on' : 'off';
}

/** The clients of a signed-in member's request. */
function grpc() {
	const { locals } = getRequestEvent();
	if (locals.member === null) error(401, 'Not signed in');
	return locals.grpc;
}

/** The member's notice preferences: one per kind of notice and channel. */
export const preferences = query(async () => {
	const { categories } = await required(grpc().api(PreferenceServiceDefinition).getPreferences({}));
	return categories.flatMap(({ category, channels }) => {
		const name = CATEGORIES[category as keyof typeof CATEGORIES];
		if (name === undefined) return [];
		return channels.map(({ channel, enabled }) => ({
			category: name,
			channel,
			setting: settingOf(enabled)
		}));
	});
});

/** A page of the member's inbox, `pageToken` from the page's `?page=`. */
export const inbox = query('unchecked', async (pageToken: string) => {
	if (typeof pageToken !== 'string') error(400, 'Bad request');
	const { items, nextPageToken } = await required(
		grpc().api(InboxServiceDefinition).listInboxItems({ page: { pageSize: PAGE_SIZE, pageToken } })
	);
	return {
		items: items.map(({ id, title, body, createdAt, readAt }) => ({
			id,
			title,
			body,
			createdAt: createdAt ?? null,
			unread: readAt === undefined
		})),
		nextPage: nextPageToken || null
	};
});

/**
 * Set where one kind of notice goes, `setPreference.for(`${category}:${channel}`)`:
 * on, off, or the kind's default.
 */
export const setPreference = form('unchecked', async (data: { id: string; setting: string }) => {
	const [name = '', channel = ''] = field(data, 'id').split(':');
	const category = CATEGORY_OF.get(name);
	const setting = field(data, 'setting');
	if (category === undefined || !['default', 'on', 'off'].includes(setting)) refuse({ error: 'invalid' });
	await attempt(() =>
		grpc()
			.api(PreferenceServiceDefinition)
			.setPreference({ category, channel, enabled: setting === 'default' ? undefined : setting === 'on' })
	);
	return { done: 'saved' as const };
});

/** Mark the inbox item its submit button names in `item_id` read. */
export const markRead = form('unchecked', async (data: { item_id: string }) => {
	const itemId = field(data, 'item_id');
	await attempt(() => grpc().api(InboxServiceDefinition).markInboxItemRead({ itemId }));
	return { done: 'read' as const };
});

/** Mark every inbox item read; the result counts those that were unread. */
export const markAllRead = form('unchecked', async () => {
	const { marked } = await attempt(() => grpc().api(InboxServiceDefinition).markAllInboxItemsRead({}));
	return { marked };
});
