<script lang="ts">
	import { Text, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import Pager from '#lib/components/pager.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { accountLabel, exponentOf } from '#lib/books.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// A shared view names only the shared account; a shared transaction's comes without its institution.
	const accountName = () => (data.account === null ? data.accountName : accountLabel(data.account));
</script>

<PageTitle parts={[data.account === null ? data.transaction?.payee || m.share_transaction() : accountLabel(data.account)]} />

<Page>
	<Text type="body-compact-01" color="secondary">{m.share_shared_view()}</Text>
	{#if data.account !== null}
		<Tile>
			<div class="card">
				<Text type="body-compact-01" color="secondary">
					{accountKindLabel(data.account.kind)} · {data.account.currency}
					{#if data.account.ownerName}· {data.account.ownerName}{/if}
				</Text>
				<Text tag="h1" type="heading-05">{accountLabel(data.account)}</Text>
				<Text type="heading-06" class="amount">
					{formatAmount(data.account.balance, data.account.currency, exponentOf(data.currencies, data.account.currency))}
				</Text>
			</div>
		</Tile>
		<TransactionTable
			transactions={data.transactions}
			{accountName}
			categories={data.categories}
			currencies={data.currencies}
		/>
		<Pager next={data.next} />
	{:else if data.transaction !== null}
		<Text tag="h1" type="heading-05">{data.transaction.payee || m.share_transaction()}</Text>
		<TransactionTable
			transactions={[data.transaction]}
			{accountName}
			categories={data.categories}
			currencies={data.currencies}
		/>
	{/if}
</Page>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-03);
	}

	.card :global(.amount) {
		font-variant-numeric: tabular-nums;
	}
</style>
