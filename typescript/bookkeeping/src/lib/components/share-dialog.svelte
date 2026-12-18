<script lang="ts">
	import { enhance } from '$app/forms';
	import { page } from '$app/state';
	import { IconCopy, IconTrash } from '@tabler/icons-svelte';
	import { toast } from 'svelte-sonner';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { shareLinks } from '#lib/shares.remote.js';

	/**
	 * The share links of an account or a transaction: copy or revoke one, or
	 * make a new one. Posts to this page's `share` and `revokeShare` actions.
	 */
	let {
		target,
		open = $bindable(false)
	}: { target: { accountId: string } | { transactionId: string }; open?: boolean } = $props();

	const links = $derived(open ? shareLinks(target) : null);
	let expires = $state('never');

	const url = (token: string) => `${page.url.origin}/s/${token}`;

	async function copy(token: string) {
		await navigator.clipboard.writeText(url(token));
		toast.success(m.share_copied());
	}

	/** After a post, the page's data and the list both follow. */
	const refresh = () =>
		async ({ update }: { update: () => Promise<void> }) => {
			await update();
			await links?.refresh();
		};

	const expiryItems = [
		{ value: 'never', label: m.share_expires_never() },
		{ value: '1', label: m.share_expires_day() },
		{ value: '7', label: m.share_expires_week() },
		{ value: '30', label: m.share_expires_month() }
	];
</script>

<Dialog.Root bind:open>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>{m.share_title()}</Dialog.Title>
			<Dialog.Description>{m.share_description()}</Dialog.Description>
		</Dialog.Header>
		<Item.Group class="gap-2">
			{#each links?.current ?? [] as link (link.id)}
				{@const expired = link.expiresAt !== null && new Date(link.expiresAt) <= new Date()}
				<Item.Root variant="outline" size="sm">
					<Item.Content class="min-w-0">
						<Item.Title class="truncate font-mono text-xs">{url(link.token)}</Item.Title>
						<Item.Description>
							{expired
								? m.share_expired()
								: link.expiresAt === null
									? m.share_never_expires()
									: m.share_expires_at({ at: new Date(link.expiresAt).toLocaleString() })}
						</Item.Description>
					</Item.Content>
					<Item.Actions>
						<Button variant="outline" size="icon-sm" aria-label={m.share_copy()} title={m.share_copy()} onclick={() => copy(link.token)}>
							<IconCopy />
						</Button>
						<form method="POST" action={formAction('revokeShare')} use:enhance={refresh}>
							<input type="hidden" name="id" value={link.id} />
							<Button type="submit" variant="outline" size="icon-sm" aria-label={m.share_revoke()} title={m.share_revoke()}>
								<IconTrash />
							</Button>
						</form>
					</Item.Actions>
				</Item.Root>
			{:else}
				<p class="text-sm text-muted-foreground">{links?.loading ? m.loading() : m.share_none()}</p>
			{/each}
		</Item.Group>
		<form method="POST" action={formAction('share')} use:enhance={refresh} class="flex items-end gap-2">
			{#if 'accountId' in target}
				<input type="hidden" name="account_id" value={target.accountId} />
			{:else}
				<input type="hidden" name="transaction_id" value={target.transactionId} />
			{/if}
			<Field.Field class="flex-1">
				<Field.FieldLabel for="share-expires">{m.share_expires()}</Field.FieldLabel>
				<FormSelect id="share-expires" name="expires" items={expiryItems} bind:value={expires} class="w-full" />
			</Field.Field>
			<Button type="submit">{m.share_create()}</Button>
		</form>
	</Dialog.Content>
</Dialog.Root>
