<script lang="ts">
	import { untrack } from 'svelte';
	import { page } from '$app/state';
	import {
		Button,
		ContainedList,
		ContainedListItem,
		DataTable,
		EmptyState,
		Heading,
		Section,
		Stack,
		Tag,
		Text
	} from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Notification from 'carbon-icons-svelte/lib/Notification.svelte';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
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

	/** The preferences as table rows, keyed like their forms. */
	const rows = $derived(settings.map((preference) => ({ ...preference, id: keyOf(preference) })));
	type Row = (typeof rows)[number];
	const headers: DataTableHeader<Row>[] = [
		{ key: 'category', value: m.notifications_category() },
		{ key: 'channel', value: m.notifications_channel() },
		{ key: 'setting', value: m.notifications_setting() }
	];
</script>

<PageTitle parts={[m.notifications_title()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.notifications_title()}</Heading>

	<Section level={2}>
		<Stack gap={5}>
			<Heading type="heading-03">{m.notifications_inbox()}</Heading>
			<Deferred value={inbox(page.url.searchParams.get('page') ?? '')} rows={4}>
				{#snippet children({ items, nextPage })}
					<Stack gap={5}>
						{#if items.length === 0}
							<EmptyState size="sm" titleText={m.notifications_inbox_none()}>
								<svelte:fragment slot="illustration"><Notification size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							{#if items.some((item) => item.unread)}
								<form {...markAllRead} class="mark-all">
									<Button type="submit" kind="tertiary" size="small">{m.notifications_mark_all_read()}</Button>
								</form>
							{/if}
							<ContainedList>
								{#each items as item (item.id)}
									<ContainedListItem icon={Notification}>
										<div class="item" class:read={!item.unread}>
											<div class="info">
												<Stack gap={3}>
													<div class="heading">
														<span class="title">{item.title}</span>
														{#if item.unread}
															<Tag size="sm" type="blue">{m.notifications_unread()}</Tag>
														{/if}
													</div>
													<p class="body">{item.body}</p>
													{#if item.createdAt}
														<Text type="helper-text-01" color="secondary">{formatDate(item.createdAt)}</Text>
													{/if}
												</Stack>
											</div>
											{#if item.unread}
												<Button
													form="mark-read"
													{...markRead.fields.item_id.as('submit', item.id)}
													kind="ghost"
													size="small"
												>
													{m.notifications_mark_read()}
												</Button>
											{/if}
										</div>
									</ContainedListItem>
								{/each}
							</ContainedList>
						{/if}
						<Pager next={nextPage} />
					</Stack>
				{/snippet}
			</Deferred>
			<form id="mark-read" {...markRead}></form>
		</Stack>
	</Section>

	<Section level={2}>
		<Stack gap={5}>
			<Stack gap={3}>
				<Heading type="heading-03">{m.notifications_preferences()}</Heading>
				<Text color="secondary">{m.notifications_preferences_hint()}</Text>
			</Stack>
			<DataTable {headers} {rows}>
				<svelte:fragment slot="cell" let:row let:cell>
					{#if cell.key === 'category'}
						<span class="category">{CATEGORY_LABELS[row.category]()}</span>
					{:else if cell.key === 'channel'}
						{channelLabel(row.channel)}
					{:else}
						{@const id = `preference-${row.category}-${row.channel}`}
						{@const save = setPreference.for(row.id)}
						<form {...save.enhance(keepValues)} class="preference">
							<label for={id} class="bx--visually-hidden">
								{m.notifications_setting_label({
									category: CATEGORY_LABELS[row.category](),
									channel: channelLabel(row.channel)
								})}
							</label>
							<FormSelect
								{id}
								name={save.fields.setting.as('text').name}
								value={row.setting}
								items={[
									{ value: 'default', label: m.notifications_default() },
									{ value: 'on', label: m.notifications_on() },
									{ value: 'off', label: m.notifications_off() }
								]}
							/>
							<Button type="submit" kind="tertiary" size="small">{m.notifications_save()}</Button>
						</form>
					{/if}
				</svelte:fragment>
			</DataTable>
		</Stack>
	</Section>
</Stack>

<style>
	.mark-all {
		display: flex;
		justify-content: flex-end;
	}

	/* Carbon's item action slot fits one icon button: text buttons sit beside the text, below it when narrow. */
	.item {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-04);
	}

	.info {
		flex: 1 1 15rem;
		min-width: 0;
	}

	/* A notice already read steps back. */
	.read .title,
	.read .body {
		color: var(--cds-text-secondary);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.title {
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-heading-compact-01-line-height);
		overflow-wrap: anywhere;
	}

	.body {
		white-space: pre-line;
		overflow-wrap: anywhere;
	}

	.category {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.preference {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}
</style>
