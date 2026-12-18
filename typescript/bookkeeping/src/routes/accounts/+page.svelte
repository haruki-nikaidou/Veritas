<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconWallet } from '@tabler/icons-svelte';
	import AccountDialog from '#lib/components/account-dialog.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { exponentOf, type AccountView } from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(() => form, doneMessage);

	/** Accounts in use, by owner when everyone's are shown. */
	const groups = $derived.by(() => {
		const byOwner = new Map<string, { name: string; accounts: AccountView[] }>();
		for (const account of data.accounts) {
			if (account.archived) continue;
			const key = data.all ? account.ownerId : '';
			const group = byOwner.get(key) ?? { name: account.ownerName, accounts: [] };
			group.accounts.push(account);
			byOwner.set(key, group);
		}
		return [...byOwner.values()];
	});
	const archived = $derived(data.accounts.filter((a) => a.archived));
</script>

{#snippet list(accounts: AccountView[])}
	<Item.Group class="gap-2">
		{#each accounts as account (account.id)}
			<Item.Root variant="outline" size="sm">
				{#snippet child({ props })}
					<a href={resolve('/accounts/[id]', { id: account.id })} {...props}>
						<Item.Media variant="icon"><IconWallet /></Item.Media>
						<Item.Content>
							<Item.Title>
								{account.name}
								{#if account.archived}<Badge variant="outline">{m.account_archived()}</Badge>{/if}
							</Item.Title>
							<Item.Description>{accountKindLabel(account.kind)} · {account.currency}</Item.Description>
						</Item.Content>
						<span class="tabular-nums">
							{formatAmount(account.balance, account.currency, exponentOf(data.currencies, account.currency))}
						</span>
					</a>
				{/snippet}
			</Item.Root>
		{/each}
	</Item.Group>
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex items-center justify-between gap-4">
			<h1 class="text-2xl font-semibold">{m.nav_accounts()}</h1>
			<AccountDialog action="?/create" label={m.account_add()} currencies={data.currencies} owner={data.all} />
		</div>
		{#if data.accounts.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><IconWallet /></Empty.Media>
					<Empty.Title>{m.account_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{/if}
		{#each groups as group, i (i)}
			<section class="flex flex-col gap-2">
				{#if data.all}<h2 class="font-semibold">{group.name}</h2>{/if}
				{@render list(group.accounts)}
			</section>
		{/each}
		{#if archived.length > 0}
			<details class="flex flex-col gap-2">
				<summary class="cursor-pointer text-sm text-muted-foreground">
					{m.account_archived_count({ count: archived.length })}
				</summary>
				<div class="pt-2">{@render list(archived)}</div>
			</details>
		{/if}
	</div>
</div>
