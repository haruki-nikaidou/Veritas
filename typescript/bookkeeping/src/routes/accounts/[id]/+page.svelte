<script lang="ts">
	import { IconArchive, IconShare } from '@tabler/icons-svelte';
	import AccountDialog from '#lib/components/account-dialog.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InvestmentCard from '#lib/components/investment-card.svelte';
	import Pager from '#lib/components/pager.svelte';
	import ShareDialog from '#lib/components/share-dialog.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { accountLabel, exponentOf, type TransactionView } from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { decimalOf, formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(() => form, doneMessage);

	let shareAccountOpen = $state(false);
	let selected = $state<TransactionView | null>(null);
	let editOpen = $state(false);
	let deleteOpen = $state(false);
	let shareOpen = $state(false);

	const exponent = $derived(exponentOf(data.currencies, data.account.currency));
	const accountName = (id: string) => {
		const account = data.accounts.find((a) => a.id === id);
		return account && accountLabel(account);
	};
	/** Every field `update` takes, so Archive changes nothing else. */
	const accountFields = $derived({
		id: data.account.id,
		name: data.account.name,
		kind: data.account.kind,
		opening_balance: decimalOf(data.account.openingBalance, exponent),
		note: data.account.note,
		institution: data.account.institutionId ?? '',
		archived: String(!data.account.archived)
	});
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<Card.Root>
			<Card.Header>
				<Card.Description class="flex flex-wrap items-center gap-2">
					{#if data.account.institutionName}{data.account.institutionName} ·{/if}
					{accountKindLabel(data.account.kind)} · {data.account.currency}
					{#if data.account.ownerName}· {data.account.ownerName}{/if}
					{#if data.account.archived}<Badge variant="outline">{m.account_archived()}</Badge>{/if}
				</Card.Description>
				<Card.Title><h1 class="text-2xl font-semibold">{data.account.name}</h1></Card.Title>
				<Card.Action class="flex flex-wrap gap-2">
					<Button variant="outline" size="sm" onclick={() => (shareAccountOpen = true)}>
						<IconShare data-icon="inline-start" />{m.share()}
					</Button>
					<AccountDialog
						action="?/update"
						label={m.edit()}
						account={data.account}
						currencies={data.currencies}
						institutions={data.institutions}
					/>
					<ConfirmForm
						action="?/archive"
						label={data.account.archived ? m.account_unarchive() : m.account_archive()}
						title={data.account.archived ? m.account_unarchive() : m.account_archive()}
						description={data.account.archived ? m.account_unarchive_description() : m.account_archive_description()}
						confirm={data.account.archived ? m.account_unarchive() : m.account_archive()}
						variant="outline"
						fields={accountFields}
					/>
					<ConfirmForm
						action="?/delete"
						label={m.delete()}
						title={m.account_delete_title({ name: data.account.name })}
						description={m.account_delete_description()}
						confirm={m.delete()}
						fields={{ id: data.account.id }}
					/>
				</Card.Action>
			</Card.Header>
			<Card.Content class="flex flex-col gap-1">
				<span class="text-3xl font-semibold tabular-nums">
					{formatAmount(data.account.balance, data.account.currency, exponent)}
				</span>
				<span class="text-sm text-muted-foreground">
					{m.account_opening_is({ amount: formatAmount(data.account.openingBalance, data.account.currency, exponent) })}
				</span>
				{#if data.account.note}<p class="pt-2 text-sm whitespace-pre-line">{data.account.note}</p>{/if}
			</Card.Content>
		</Card.Root>

		{#if data.investment !== null}
			<InvestmentCard
				investment={data.investment}
				accounts={data.accounts}
				categories={data.categories}
				currencies={data.currencies}
			/>
		{/if}

		<div class="flex items-center justify-between gap-4">
			<h2 class="text-lg font-semibold">{m.nav_transactions()}</h2>
			{#if !data.account.archived}
				<TransactionDialog
					label={m.tx_add()}
					accounts={data.accounts}
					categories={data.categories}
					currencies={data.currencies}
				/>
			{/if}
		</div>
		<TransactionTable
			transactions={data.transactions}
			{accountName}
			categories={data.categories}
			currencies={data.currencies}
			onedit={(tx) => {
				selected = tx;
				editOpen = true;
			}}
			ondelete={(tx) => {
				selected = tx;
				deleteOpen = true;
			}}
			onshare={(tx) => {
				selected = tx;
				shareOpen = true;
			}}
		/>
		<Pager next={data.next} />
	</div>
</div>

<ShareDialog target={{ accountId: data.account.id }} bind:open={shareAccountOpen} />

{#if selected !== null}
	{#key selected.id}
		<TransactionDialog
			transaction={selected}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
			bind:open={editOpen}
		/>
		<ShareDialog target={{ transactionId: selected.id }} bind:open={shareOpen} />
	{/key}
	<ConfirmForm
		action="/transactions?/delete"
		title={m.tx_delete_title()}
		description={m.tx_delete_description()}
		confirm={m.delete()}
		fields={{ id: selected.id }}
		bind:open={deleteOpen}
	/>
{/if}
