<script lang="ts">
	import { page } from '$app/state';
	import { Button, ComposedModal, ContainedList, ModalBody, ModalHeader, Stack, Text } from 'carbon-components-svelte';
	import Copy from 'carbon-icons-svelte/lib/Copy.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import { toast } from 'ui-carbon/toast';
	import FormSelect from '#lib/components/form-select.svelte';
	import ListRow from '#lib/components/list-row.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { createShareLink, revokeShareLink, shareLinks } from '#lib/shares.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * The share links of an account or a transaction: copy or revoke one, or
	 * make a new one. A submission refreshes the list.
	 */
	let {
		target,
		open = $bindable(false)
	}: { target: { accountId: string } | { transactionId: string }; open?: boolean } = $props();

	const links = $derived(open ? shareLinks(target) : null);
	const share = $derived(createShareLink.for('accountId' in target ? target.accountId : target.transactionId));
	let expires = $state('never');

	toastForm(() => share, () => m.done_share_created());

	const url = (token: string) => `${page.url.origin}/s/${token}`;

	async function copy(token: string) {
		await navigator.clipboard.writeText(url(token));
		toast.success(m.share_copied());
	}

	const expiryItems = [
		{ value: 'never', label: m.share_expires_never() },
		{ value: '1', label: m.share_expires_day() },
		{ value: '7', label: m.share_expires_week() },
		{ value: '30', label: m.share_expires_month() }
	];
</script>

<ComposedModal bind:open lazy>
	<ModalHeader title={m.share_title()} iconDescription={m.dialog_close()} />
	<ModalBody>
		<Stack gap={6}>
			<p>{m.share_description()}</p>
			{#if links?.current?.length}
				<ContainedList>
					{#each links.current as link (link.id)}
						{@const revoke = revokeShareLink.for(link.id)}
						{@const expired = link.expiresAt !== null && new Date(link.expiresAt) <= new Date()}
						{#snippet title()}
							<Text tag="span" type="code-01" lines={1}>{url(link.token)}</Text>
						{/snippet}
						{#snippet description()}
							{expired
								? m.share_expired()
								: link.expiresAt === null
									? m.share_never_expires()
									: m.share_expires_at({ at: new Date(link.expiresAt).toLocaleString() })}
						{/snippet}
						{#snippet actions()}
							<Button
								kind="ghost"
								size="small"
								icon={Copy}
								iconDescription={m.share_copy()}
								onclick={() => copy(link.token)}
							/>
							<!-- Its toasts are its own: the form goes with the link it revokes. -->
							<form
								{...revoke.enhance(async ({ submit }) => {
									if (await submit()) toast.success(m.done_share_revoked());
									else for (const issue of revoke.fields.allIssues() ?? []) toast.error(issue.message);
								})}
							>
								<Button type="submit" kind="ghost" size="small" icon={TrashCan} iconDescription={m.share_revoke()} />
							</form>
						{/snippet}
						<ListRow {title} {description} {actions} />
					{/each}
				</ContainedList>
			{:else}
				<Text type="body-compact-01" color="secondary">{links?.loading ? m.loading() : m.share_none()}</Text>
			{/if}
			<form {...share.enhance(keepValues)} class="create">
				{#if 'accountId' in target}
					<input {...share.fields.account_id.as('hidden', target.accountId)} />
				{:else}
					<input {...share.fields.transaction_id.as('hidden', target.transactionId)} />
				{/if}
				<div class="expiry">
					<FormSelect
						id="share-expires"
						name={share.fields.expires.as('text').name}
						label={m.share_expires()}
						items={expiryItems}
						bind:value={expires}
					/>
				</div>
				<Button type="submit" size="field" disabled={share.pending > 0}>{m.share_create()}</Button>
			</form>
		</Stack>
	</ModalBody>
</ComposedModal>

<style>
	.create {
		display: flex;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}

	.expiry {
		flex: 1;
		min-inline-size: 0;
	}
</style>
