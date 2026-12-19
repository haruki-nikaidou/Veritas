<script lang="ts">
	import Pager from '#lib/components/pager.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import * as Card from '#lib/components/ui/card/index.js';
	import { accountLabel, exponentOf } from '#lib/books.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// A shared view names only the shared account; a shared transaction's comes without its institution.
	const accountName = () => (data.account === null ? data.accountName : accountLabel(data.account));
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<p class="text-sm text-muted-foreground">{m.share_shared_view()}</p>
		{#if data.account !== null}
			<Card.Root>
				<Card.Header>
					<Card.Description>
						{accountKindLabel(data.account.kind)} · {data.account.currency}
						{#if data.account.ownerName}· {data.account.ownerName}{/if}
					</Card.Description>
					<Card.Title><h1 class="text-2xl font-semibold">{accountLabel(data.account)}</h1></Card.Title>
				</Card.Header>
				<Card.Content>
					<span class="text-3xl font-semibold tabular-nums">
						{formatAmount(data.account.balance, data.account.currency, exponentOf(data.currencies, data.account.currency))}
					</span>
				</Card.Content>
			</Card.Root>
			<TransactionTable
				transactions={data.transactions}
				{accountName}
				categories={data.categories}
				currencies={data.currencies}
			/>
			<Pager next={data.next} />
		{:else if data.transaction !== null}
			<h1 class="text-2xl font-semibold">{data.transaction.payee || m.share_transaction()}</h1>
			<TransactionTable
				transactions={[data.transaction]}
				{accountName}
				categories={data.categories}
				currencies={data.currencies}
			/>
		{/if}
	</div>
</div>
