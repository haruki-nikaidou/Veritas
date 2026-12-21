<script lang="ts">
	import {
		EmptyState,
		OverflowMenu,
		OverflowMenuItem,
		Table,
		TableBody,
		TableCell,
		TableHead,
		TableHeader,
		TableRow,
		Tag,
		Text
	} from 'carbon-components-svelte';
	import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
	import ListBulleted from 'carbon-icons-svelte/lib/ListBulleted.svelte';
	import Share from 'carbon-icons-svelte/lib/Share.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import Icon from '#lib/components/icon.svelte';
	import { exponentOf, type CategoryView, type CurrencyView, type TransactionView } from '#lib/books.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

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
	<EmptyState size="sm" titleText={m.tx_none()}>
		<svelte:fragment slot="illustration"><ListBulleted size={32} /></svelte:fragment>
	</EmptyState>
{:else}
	<!-- Narrow screens leave out the category, then the account. -->
	<div class="transactions">
		<Table size="medium">
			<TableHead>
				<TableRow>
					<TableHeader>{m.tx_date()}</TableHeader>
					<TableHeader>{m.tx_payee()}</TableHeader>
					<TableHeader class="category">{m.tx_category()}</TableHeader>
					<TableHeader class="account">{m.tx_account()}</TableHeader>
					<TableHeader class="amount">{m.tx_amount()}</TableHeader>
					{#if menu}
						<TableHeader class="menu"><span class="bx--visually-hidden">{m.actions()}</span></TableHeader>
					{/if}
				</TableRow>
			</TableHead>
			<TableBody>
				{#each transactions as tx (tx.id)}
					{@const category = categoryOf(tx.categoryId)}
					<TableRow>
						<TableCell class="date">{tx.occurredOn}</TableCell>
						<TableCell>
							<span class="payee">
								<Text tag="span" type="inherit" lines={1}>
									{tx.payee || (tx.kind === 'transfer' ? m.kind_transfer() : '')}
								</Text>
								{#if tx.public}<Tag type="gray" size="sm">{m.tx_public()}</Tag>{/if}
							</span>
							{#if tx.note}
								<Text type="helper-text-01" color="secondary" lines={1}>{tx.note}</Text>
							{/if}
						</TableCell>
						<TableCell class="category">
							{#if category}
								<span class="with-icon"><Icon icon={category.icon} />{category.name}</span>
							{:else if tx.kind !== 'transfer'}
								<Text tag="span" type="inherit" color="secondary">{m.tx_uncategorized()}</Text>
							{/if}
						</TableCell>
						<TableCell class="account">{place(tx)}</TableCell>
						<TableCell class="amount {tx.kind}">
							{tx.kind === 'expense' ? '−' : tx.kind === 'income' ? '+' : ''}{formatAmount(
								tx.amount,
								tx.currency,
								exponentOf(currencies, tx.currency)
							)}
						</TableCell>
						{#if menu}
							<TableCell class="menu">
								{#if tx.editable}
									<OverflowMenu flipped size="sm" iconDescription={m.actions()}>
										{#if onedit}
											<OverflowMenuItem icon={Edit} text={m.edit()} on:click={() => onedit(tx)} />
										{/if}
										{#if onshare}
											<OverflowMenuItem icon={Share} text={m.share()} on:click={() => onshare(tx)} />
										{/if}
										{#if ondelete}
											<OverflowMenuItem danger icon={TrashCan} text={m.delete()} on:click={() => ondelete(tx)} />
										{/if}
									</OverflowMenu>
								{/if}
							</TableCell>
						{/if}
					</TableRow>
				{/each}
			</TableBody>
		</Table>
	</div>
{/if}

<style>
	.transactions :global(.date),
	.transactions :global(.amount) {
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}

	.transactions :global(.amount) {
		text-align: end;
	}

	.transactions :global(th.amount .bx--table-header-label) {
		justify-content: flex-end;
		text-align: end;
	}

	.transactions :global(.amount.expense) {
		color: var(--cds-text-error);
	}

	.transactions :global(.amount.income) {
		color: var(--cds-support-success);
	}

	.transactions :global(.menu) {
		inline-size: var(--cds-spacing-09);
		padding-inline: 0;
	}

	.payee,
	.with-icon {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: 0;
	}

	@media (max-width: 42rem) {
		.transactions :global(.category) {
			display: none;
		}
	}

	@media (max-width: 30rem) {
		.transactions :global(.account) {
			display: none;
		}
	}
</style>
