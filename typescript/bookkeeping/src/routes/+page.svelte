<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconAlertTriangle, IconReceipt, IconWallet } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import PayoutList from '#lib/components/payout-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import { accountLabel, exponentOf, type RecurringView } from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { paymentsPath } from '#lib/paths.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// The dialogs here post to other pages' actions; their results land in `page.form`.
	toastResults(() => page.form as object | null, doneMessage);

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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		{#if data.currencies.length === 0}
			<Alert.Root>
				<IconAlertTriangle />
				<Alert.Title>{m.home_no_currency()}</Alert.Title>
				<Alert.Description>{m.home_no_currency_hint()}</Alert.Description>
			</Alert.Root>
		{/if}

		<section class="flex flex-col gap-3">
			<h2 class="text-lg font-semibold">{m.home_incoming()}</h2>
			{#if data.payments.length === 0 && data.payouts.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconReceipt /></Empty.Media>
						<Empty.Title>{m.home_incoming_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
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

		<section class="flex flex-col gap-3">
			<div class="flex items-baseline justify-between gap-4">
				<h2 class="text-lg font-semibold">{m.nav_accounts()}</h2>
				{#if base !== undefined && data.accounts.length > 0}
					<span class="text-sm text-muted-foreground">
						{m.home_total({ amount: formatAmount(total, base.code, base.exponent) })}
					</span>
				{/if}
			</div>
			{#if data.accounts.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconWallet /></Empty.Media>
						<Empty.Title>{m.account_none()}</Empty.Title>
					</Empty.Header>
					<Empty.Content>
						<Button href={resolve('/accounts')} variant="outline" size="sm">{m.account_add()}</Button>
					</Empty.Content>
				</Empty.Root>
			{:else}
				<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
					{#each data.accounts as account (account.id)}
						<a href={resolve('/accounts/[id]', { id: account.id })}>
							<Card.Root class="hover:bg-accent/50">
								<Card.Header>
									<Card.Description>{accountLabel(account)}</Card.Description>
									<Card.Title class="text-xl tabular-nums">
										{formatAmount(account.balance, account.currency, exponentOf(data.currencies, account.currency))}
									</Card.Title>
								</Card.Header>
							</Card.Root>
						</a>
					{/each}
				</div>
			{/if}
		</section>

		<section class="flex flex-col gap-3">
			<div class="flex items-center justify-between gap-4">
				<h2 class="text-lg font-semibold">{m.home_latest()}</h2>
				<div class="flex gap-2">
					<Button href={resolve('/transactions')} variant="ghost" size="sm">{m.home_all_transactions()}</Button>
					<TransactionDialog
						label={m.tx_add()}
						accounts={data.accounts}
						categories={data.categories}
						currencies={data.currencies}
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
	</div>
</div>

{#if selected !== null}
	{#key selected.id}
		<RecordDialog payment={selected} currencies={data.currencies} bind:open={recordOpen} />
	{/key}
	<ConfirmForm
		action={`${paymentsPath(selected.kind)}?/skip`}
		title={m.recurring_skip_title({ name: selected.name })}
		description={m.recurring_skip_description({ day: selected.nextDueOn ?? '' })}
		confirm={m.recurring_skip()}
		variant="default"
		fields={{ id: selected.id, due_on: selected.nextDueOn ?? '' }}
		bind:open={skipOpen}
	/>
{/if}
