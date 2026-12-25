<script lang="ts">
	import { page } from '$app/state';
	import { Button, Tag, Text, Tile } from 'carbon-components-svelte';
	import Share from 'carbon-icons-svelte/lib/Share.svelte';
	import AccountDialog from '#lib/components/account-dialog.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InvestmentCard from '#lib/components/investment-card.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import Pager from '#lib/components/pager.svelte';
	import ShareDialog from '#lib/components/share-dialog.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { accountDetail, archiveAccount, deleteAccount } from '#lib/accounts.remote.js';
	import { accountLabel, exponentOf, type TransactionView } from '#lib/books.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { deleteTransaction } from '#lib/transactions.remote.js';
	import type { PageProps } from './$types';

	let { data: layout }: PageProps = $props();

	const data = $derived({
		...layout,
		...(await accountDetail({
			id: page.params.id ?? '',
			all: layout.can.control,
			page: page.url.searchParams.get('page') ?? ''
		}))
	});
	const archive = $derived(archiveAccount.for(data.account.id));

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
</script>

<PageTitle parts={[accountLabel(data.account), m.nav_accounts()]} />

<Page>
	<Tile>
		<div class="card">
			<div class="header">
				<div class="heading">
					<div class="about">
						<Text tag="span" type="body-compact-01" color="secondary">
							{#if data.account.institutionName}{data.account.institutionName} ·{/if}
							{accountKindLabel(data.account.kind)} · {data.account.currency}
							{#if data.account.ownerName}· {data.account.ownerName}{/if}
						</Text>
						{#if data.account.archived}<Tag type="outline" size="sm">{m.account_archived()}</Tag>{/if}
					</div>
					<Text tag="h1" type="heading-05">{data.account.name}</Text>
				</div>
				<div class="actions">
					<Button kind="tertiary" size="small" icon={Share} onclick={() => (shareAccountOpen = true)}>{m.share()}</Button>
					<AccountDialog
						label={m.edit()}
						account={data.account}
						currencies={data.currencies}
						institutions={data.institutions}
					/>
					<ConfirmForm
						form={archive}
						label={data.account.archived ? m.account_unarchive() : m.account_archive()}
						title={data.account.archived ? m.account_unarchive() : m.account_archive()}
						description={data.account.archived ? m.account_unarchive_description() : m.account_archive_description()}
						confirm={data.account.archived ? m.account_unarchive() : m.account_archive()}
						kind="tertiary"
						success={() => m.done_account_updated()}
					>
						<input {...archive.fields.archived.as('hidden', String(!data.account.archived))} />
					</ConfirmForm>
					<ConfirmForm
						form={deleteAccount.for(data.account.id)}
						label={m.delete()}
						title={m.account_delete_title({ name: data.account.name })}
						description={m.account_delete_description()}
						confirm={m.delete()}
					/>
				</div>
			</div>
			<div class="balance">
				<Text type="heading-06" class="amount">
					{formatAmount(data.account.balance, data.account.currency, exponent)}
				</Text>
				<Text type="body-compact-01" color="secondary">
					{m.account_opening_is({ amount: formatAmount(data.account.openingBalance, data.account.currency, exponent) })}
				</Text>
				{#if data.account.note}<Text type="body-compact-01" class="note">{data.account.note}</Text>{/if}
			</div>
		</div>
	</Tile>

	{#if data.investment !== null}
		<InvestmentCard
			investment={data.investment}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
		/>
	{/if}

	<div class="transactions">
		<Text tag="h2" type="heading-03">{m.nav_transactions()}</Text>
		{#if !data.account.archived}
			<TransactionDialog
				label={m.tx_add()}
				accounts={data.accounts}
				categories={data.categories}
				currencies={data.currencies}
				memberId={data.memberId}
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
</Page>

<ShareDialog target={{ accountId: data.account.id }} bind:open={shareAccountOpen} />

{#if selected !== null}
	{#key selected.id}
		<TransactionDialog
			transaction={selected}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
			memberId={data.memberId}
			bind:open={editOpen}
		/>
		<ShareDialog target={{ transactionId: selected.id }} bind:open={shareOpen} />
	{/key}
	<ConfirmForm
		form={deleteTransaction.for(selected.id)}
		title={m.tx_delete_title()}
		description={m.tx_delete_description()}
		confirm={m.delete()}
		success={() => m.done_transaction_deleted()}
		bind:open={deleteOpen}
	/>
{/if}

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.header,
	.transactions {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.heading,
	.balance {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
		min-inline-size: 0;
	}

	.about,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.balance :global(.amount) {
		font-variant-numeric: tabular-nums;
	}

	.balance :global(.note) {
		padding-block-start: var(--cds-spacing-03);
		white-space: pre-line;
	}
</style>
