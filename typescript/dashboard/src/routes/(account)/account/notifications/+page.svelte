<script lang="ts">
	import { untrack } from 'svelte';
	import { page } from '$app/state';
	import { IconBell } from '@tabler/icons-svelte';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { inbox, markAllRead, markRead, preferences, setPreference } from '#lib/notifications.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const settings = $derived(await preferences());

	/** The key of a preference's form: `setPreference.for(key)`. */
	const keyOf = ({ category, channel }: { category: string; channel: string }) => `${category}:${channel}`;

	toastForm(() => markAllRead, (result) => m.notifications_marked({ count: result.marked ?? 0 }));
	toastForm(() => markRead, () => null);
	// One form per preference; the kinds of notice and channels are app-server's, fixed while the page is open.
	for (const preference of untrack(() => settings)) {
		toastForm(() => setPreference.for(keyOf(preference)), () => m.notifications_saved());
	}

	const CATEGORY_LABELS = {
		security: m.notifications_category_security,
		membership: m.notifications_category_membership,
		administration: m.notifications_category_administration
	};

	function channelLabel(channel: string): string {
		switch (channel) {
			case 'email':
				return m.notifications_channel_email();
			case 'inbox':
				return m.notifications_channel_inbox();
			default:
				return channel;
		}
	}
</script>

<div class="flex flex-col gap-8">
	<h1 class="text-2xl font-semibold">{m.notifications_title()}</h1>

	<section class="flex flex-col gap-4">
		<h2 class="text-xl font-semibold">{m.notifications_inbox()}</h2>
		<Deferred value={inbox(page.url.searchParams.get('page') ?? '')}>
			{#snippet skeleton()}
				<div class="flex flex-col gap-2.5">
					{#each { length: 4 }, row (row)}
						<Skeleton class="h-20 w-full" />
					{/each}
				</div>
			{/snippet}
			{#snippet children({ items, nextPage })}
				{#if items.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconBell /></Empty.Media>
							<Empty.Title>{m.notifications_inbox_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					{#if items.some((item) => item.unread)}
						<form {...markAllRead} class="self-end">
							<Button type="submit" variant="outline" size="sm">{m.notifications_mark_all_read()}</Button>
						</form>
					{/if}
					<Item.Group>
						{#each items as item (item.id)}
							<Item.Root variant={item.unread ? 'outline' : 'muted'} size="sm">
								<Item.Media variant="icon"><IconBell /></Item.Media>
								<Item.Content>
									<Item.Title>
										{item.title}
										{#if item.unread}
											<Badge>{m.notifications_unread()}</Badge>
										{/if}
									</Item.Title>
									<Item.Description class="line-clamp-none whitespace-pre-line">{item.body}</Item.Description>
									{#if item.createdAt}
										<Item.Description>{formatDate(item.createdAt)}</Item.Description>
									{/if}
								</Item.Content>
								{#if item.unread}
									<Item.Actions>
										<Button
											form="mark-read"
											{...markRead.fields.item_id.as('submit', item.id)}
											variant="ghost"
											size="sm"
										>
											{m.notifications_mark_read()}
										</Button>
									</Item.Actions>
								{/if}
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}
				<Pager next={nextPage} />
			{/snippet}
		</Deferred>
		<form id="mark-read" {...markRead}></form>
	</section>

	<section class="flex flex-col gap-4">
		<div class="flex flex-col gap-1">
			<h2 class="text-xl font-semibold">{m.notifications_preferences()}</h2>
			<p class="text-sm text-muted-foreground">{m.notifications_preferences_hint()}</p>
		</div>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>{m.notifications_category()}</Table.Head>
					<Table.Head>{m.notifications_channel()}</Table.Head>
					<Table.Head>{m.notifications_setting()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each settings as preference (keyOf(preference))}
					{@const id = `preference-${preference.category}-${preference.channel}`}
					{@const save = setPreference.for(keyOf(preference))}
					<Table.Row>
						<Table.Cell class="font-medium">{CATEGORY_LABELS[preference.category]()}</Table.Cell>
						<Table.Cell>{channelLabel(preference.channel)}</Table.Cell>
						<Table.Cell>
							<form {...save.enhance(keepValues)} class="flex items-center gap-2">
								<label for={id} class="sr-only">
									{m.notifications_setting_label({
										category: CATEGORY_LABELS[preference.category](),
										channel: channelLabel(preference.channel)
									})}
								</label>
								<FormSelect
									{id}
									name={save.fields.setting.as('text').name}
									value={preference.setting}
									items={[
										{ value: 'default', label: m.notifications_default() },
										{ value: 'on', label: m.notifications_on() },
										{ value: 'off', label: m.notifications_off() }
									]}
								/>
								<Button type="submit" variant="outline" size="sm">{m.notifications_save()}</Button>
							</form>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	</section>
</div>
