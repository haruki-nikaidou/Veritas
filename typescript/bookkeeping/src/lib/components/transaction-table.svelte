<script lang="ts">
	import { IconDots, IconListDetails, IconPencil, IconShare, IconTrash } from '@tabler/icons-svelte';
	import Icon from '#lib/components/icon.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { exponentOf, type AccountView, type CategoryView, type CurrencyView, type TransactionView } from '#lib/books.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { cn } from '#lib/utils.js';

	/**
	 * A list of transactions. `accountName` names an account by ID (a shared
	 * view knows only its own); the menu shows for an editable row when the
	 * page passes what its items do.
	 */
	let {
		transactions,
		accountName,
		categories,
		currencies,
		onedit,
		ondelete,
		onshare
	}: {
		transactions: TransactionView[];
		accountName: (id: string) => string | undefined;
		categories: CategoryView[];
		currencies: CurrencyView[];
		onedit?: (transaction: TransactionView) => void;
		ondelete?: (transaction: TransactionView) => void;
		onshare?: (transaction: TransactionView) => void;
	} = $props();

	const categoryOf = (id: string | null) => (id === null ? undefined : categories.find((c) => c.id === id));
	const menu = $derived(onedit !== undefined || ondelete !== undefined || onshare !== undefined);

	/** Where a row's money is: its account, or for someone else's public row its owner. */
	function place(tx: TransactionView): string {
		if (tx.accountId === null) return tx.ownerName;
		const from = accountName(tx.accountId) ?? '';
		if (tx.transferAccountId === null) return from;
		return `${from} → ${accountName(tx.transferAccountId) ?? ''}`;
	}
</script>

{#if transactions.length === 0}
	<Empty.Root class="border border-dashed">
		<Empty.Header>
			<Empty.Media variant="icon"><IconListDetails /></Empty.Media>
			<Empty.Title>{m.tx_none()}</Empty.Title>
		</Empty.Header>
	</Empty.Root>
{:else}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>{m.tx_date()}</Table.Head>
				<Table.Head>{m.tx_payee()}</Table.Head>
				<Table.Head class="max-md:hidden">{m.tx_category()}</Table.Head>
				<Table.Head class="max-sm:hidden">{m.tx_account()}</Table.Head>
				<Table.Head class="text-end">{m.tx_amount()}</Table.Head>
				{#if menu}<Table.Head class="w-10"><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each transactions as tx (tx.id)}
				{@const category = categoryOf(tx.categoryId)}
				<Table.Row>
					<Table.Cell class="whitespace-nowrap tabular-nums">{tx.occurredOn}</Table.Cell>
					<Table.Cell>
						<div class="flex items-center gap-2">
							<span class="truncate">{tx.payee || (tx.kind === 'transfer' ? m.kind_transfer() : '')}</span>
							{#if tx.public}<Badge variant="secondary">{m.tx_public()}</Badge>{/if}
						</div>
						{#if tx.note}<div class="truncate text-xs text-muted-foreground">{tx.note}</div>{/if}
					</Table.Cell>
					<Table.Cell class="max-md:hidden">
						{#if category}
							<span class="flex items-center gap-2"><Icon icon={category.icon} />{category.name}</span>
						{:else if tx.kind !== 'transfer'}
							<span class="text-muted-foreground">{m.tx_uncategorized()}</span>
						{/if}
					</Table.Cell>
					<Table.Cell class="max-sm:hidden">{place(tx)}</Table.Cell>
					<Table.Cell
						class={cn(
							'text-end whitespace-nowrap tabular-nums',
							tx.kind === 'expense' && 'text-red-600 dark:text-red-400',
							tx.kind === 'income' && 'text-green-600 dark:text-green-400'
						)}
					>
						{tx.kind === 'expense' ? '−' : tx.kind === 'income' ? '+' : ''}{formatAmount(
							tx.amount,
							tx.currency,
							exponentOf(currencies, tx.currency)
						)}
					</Table.Cell>
					{#if menu}
						<Table.Cell>
							{#if tx.editable}
								<DropdownMenu.Root>
									<DropdownMenu.Trigger>
										{#snippet child({ props })}
											<Button {...props} variant="ghost" size="icon-sm" aria-label={m.actions()}><IconDots /></Button>
										{/snippet}
									</DropdownMenu.Trigger>
									<DropdownMenu.Content align="end">
										{#if onedit}
											<DropdownMenu.Item onSelect={() => onedit(tx)}><IconPencil />{m.edit()}</DropdownMenu.Item>
										{/if}
										{#if onshare}
											<DropdownMenu.Item onSelect={() => onshare(tx)}><IconShare />{m.share()}</DropdownMenu.Item>
										{/if}
										{#if ondelete}
											<DropdownMenu.Item variant="destructive" onSelect={() => ondelete(tx)}>
												<IconTrash />{m.delete()}
											</DropdownMenu.Item>
										{/if}
									</DropdownMenu.Content>
								</DropdownMenu.Root>
							{/if}
						</Table.Cell>
					{/if}
				</Table.Row>
			{/each}
		</Table.Body>
	</Table.Root>
{/if}
