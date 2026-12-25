<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, ClickableTile, EmptyState, InlineNotification, Text } from 'carbon-components-svelte';
	import Receipt from 'carbon-icons-svelte/lib/Receipt.svelte';
	import Wallet from 'carbon-icons-svelte/lib/Wallet.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import PayoutList from '#lib/components/payout-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { accountLabel, exponentOf, type RecurringView } from '#lib/books.js';
	import { overview } from '#lib/home.remote.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { skipPayment } from '#lib/scheduled.remote.js';
	import type { PageProps } from './$types';

	let { data: layout }: PageProps = $props();

	const data = $derived({ ...layout, ...(await overview()) });

	let selected = $state<RecurringView | null>(null);
	let recordOpen = $state(false);
	let skipOpen = $state(false);

	const base = $derived(data.currencies.find((c) => c.isBase));
	const total = $derived(data.accounts.reduce((sum, a) => sum + a.baseBalance, 0));
	const accountName = (id: string) => {
		const account = data.accounts.find((a) => a.id === id) ?? data.archived.find((a) => a.id === id);
		return account && accountLabel(account);
	};
</script>

<PageTitle parts={[m.nav_home()]} />

<Page gap="lg">
	{#if data.currencies.length === 0}
		<InlineNotification
			kind="warning"
			lowContrast
			hideCloseButton
			title={m.home_no_currency()}
			subtitle={m.home_no_currency_hint()}
		/>
	{/if}

	<section>
		<Text tag="h2" type="heading-03">{m.home_incoming()}</Text>
		{#if data.payments.length === 0 && data.payouts.length === 0}
			<EmptyState size="sm" titleText={m.home_incoming_none()}>
				<svelte:fragment slot="illustration"><Receipt size={32} /></svelte:fragment>
			</EmptyState>
		{:else if data.payments.length > 0}
			<PaymentList
				payments={data.payments}
				platforms={data.platforms}
				categories={data.categories}
				currencies={data.currencies}
				memberId={data.memberId}
				onrecord={(payment) => {
					selected = payment;
					recordOpen = true;
				}}
				onskip={(payment) => {
					selected = payment;
					skipOpen = true;
				}}
			/>
		{/if}
		{#if data.payouts.length > 0}
			<PayoutList investments={data.payouts} currencies={data.currencies} memberId={data.memberId} />
		{/if}
	</section>

	<section>
		<div class="heading">
			<Text tag="h2" type="heading-03">{m.nav_accounts()}</Text>
			{#if base !== undefined && data.accounts.length > 0}
				<Text tag="span" type="body-compact-01" color="secondary">
					{m.home_total({ amount: formatAmount(total, base.code, base.exponent) })}
				</Text>
			{/if}
		</div>
		{#if data.accounts.length === 0}
			<EmptyState size="sm" titleText={m.account_none()}>
				<svelte:fragment slot="illustration"><Wallet size={32} /></svelte:fragment>
				<Button href={resolve('/accounts')} kind="tertiary" size="small">{m.account_add()}</Button>
			</EmptyState>
		{:else}
			<div class="accounts">
				{#each data.accounts as account (account.id)}
					<ClickableTile href={resolve('/accounts/[id]', { id: account.id })}>
						<Text type="body-compact-01" color="secondary">{accountLabel(account)}</Text>
						<Text type="heading-04" class="amount">
							{formatAmount(account.balance, account.currency, exponentOf(data.currencies, account.currency))}
						</Text>
					</ClickableTile>
				{/each}
			</div>
		{/if}
	</section>

	<section>
		<div class="heading">
			<Text tag="h2" type="heading-03">{m.home_latest()}</Text>
			<div class="buttons">
				<Button href={resolve('/transactions')} kind="ghost" size="small">{m.home_all_transactions()}</Button>
				<TransactionDialog
					label={m.tx_add()}
					accounts={data.accounts}
					categories={data.categories}
					currencies={data.currencies}
					memberId={data.memberId}
					hideInvestment
				/>
			</div>
		</div>
		<TransactionTable
			transactions={data.transactions}
			{accountName}
			categories={data.categories}
			currencies={data.currencies}
		/>
	</section>
</Page>

{#if selected !== null}
	{#key selected.id}
		<RecordDialog payment={selected} currencies={data.currencies} bind:open={recordOpen} />
	{/key}
	<ConfirmForm
		form={skipPayment.for(selected.id)}
		title={m.recurring_skip_title({ name: selected.name })}
		description={m.recurring_skip_description({ day: selected.nextDueOn ?? '' })}
		confirm={m.recurring_skip()}
		kind="primary"
		success={() => m.done_payment_skipped()}
		bind:open={skipOpen}
	>
		<input {...skipPayment.for(selected.id).fields.due_on.as('hidden', selected.nextDueOn ?? '')} />
	</ConfirmForm>
{/if}

<style>
	section {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--cds-spacing-03) var(--cds-spacing-05);
	}

	.buttons {
		display: flex;
		gap: var(--cds-spacing-03);
	}

	.accounts {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: var(--cds-spacing-03);
	}

	.accounts :global(.amount) {
		font-variant-numeric: tabular-nums;
	}

	@media (max-width: 66rem) {
		.accounts {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (max-width: 42rem) {
		.accounts {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
