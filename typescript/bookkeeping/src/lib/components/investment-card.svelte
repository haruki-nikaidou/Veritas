<script lang="ts">
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InvestmentTermsDialog from '#lib/components/investment-terms-dialog.svelte';
	import NoticeDialog from '#lib/components/notice-dialog.svelte';
	import PayoutDialog from '#lib/components/payout-dialog.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import {
		accountLabel,
		exponentOf,
		type AccountView,
		type CategoryView,
		type CurrencyView,
		type InvestmentView
	} from '#lib/books.js';
	import { earliestWithdrawal, payoutPrincipal } from '#lib/investments.js';
	import { investmentKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The terms of an account that is an investment, what it is worth, and
	 * what can be done with it while it is open. `accounts` are its owner's.
	 * Its dialogs post to the page's `updateInvestment`, `recordPayout`,
	 * `giveNotice` and `cancelNotice` actions.
	 */
	let {
		investment,
		accounts,
		categories,
		currencies
	}: {
		investment: InvestmentView;
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
	} = $props();

	const exponent = $derived(exponentOf(currencies, investment.currency));
	const amount = (minor: number) => formatAmount(minor, investment.currency, exponent);
	const notice = $derived(investment.kind === 'notice_deposit');
	const open = $derived(investment.closedOn === null);
	const payoutAccount = $derived(accounts.find((a) => a.id === investment.payoutAccountId));
	const category = $derived(categories.find((c) => c.id === investment.categoryId));

	/** The terms as label and value, in reading order. */
	const terms = $derived.by(() => {
		const rows: [string, string][] = [
			[m.investment_rate(), m.investment_rate_value({ rate: investment.rate })],
			[m.investment_opened_on(), investment.openedOn]
		];
		if (notice) {
			rows.push(
				[m.investment_min_hold_days(), m.investment_days({ count: investment.minHoldDays })],
				[m.investment_notice_days(), m.investment_days({ count: investment.noticeDays })],
				[m.investment_earliest_withdrawal(), earliestWithdrawal(investment.openedOn, investment.minHoldDays)]
			);
			if (open) {
				rows.push([
					m.investment_pending_withdrawal(),
					investment.payoutOn === null
						? m.investment_no_notice()
						: m.investment_withdrawal_value({ day: investment.payoutOn, amount: amount(payoutPrincipal(investment)) })
				]);
			}
		} else if (investment.payoutOn !== null) {
			rows.push([m.investment_matures_on(), investment.payoutOn]);
		}
		rows.push(
			[m.investment_payout_account(), payoutAccount === undefined ? m.institution_none() : accountLabel(payoutAccount)],
			[m.investment_category(), category?.name ?? m.tx_uncategorized()]
		);
		return rows;
	});
</script>

<Card.Root>
	<Card.Header>
		<Card.Description class="flex flex-wrap items-center gap-2">
			{investmentKindLabel(investment.kind)}
			{#if investment.autoRecord}<Badge variant="outline">{m.recurring_auto_badge()}</Badge>{/if}
			{#if investment.closedOn !== null}
				<Badge variant="secondary">{m.investment_closed_on({ day: investment.closedOn })}</Badge>
			{/if}
		</Card.Description>
		<Card.Title><h2 class="text-lg font-semibold">{m.investment_title()}</h2></Card.Title>
		{#if open}
			<Card.Action class="flex flex-wrap justify-end gap-2">
				<InvestmentTermsDialog {investment} {accounts} {categories} />
				{#if notice}
					<NoticeDialog {investment} />
				{/if}
				{#if investment.payoutOn !== null}
					<PayoutDialog {investment} {accounts} {currencies} label={m.investment_record_payout()} />
					{#if notice}
						<ConfirmForm
							action="?/cancelNotice"
							label={m.investment_cancel_notice()}
							title={m.investment_cancel_notice_title({ name: accountLabel(investment) })}
							description={m.investment_cancel_notice_description({ day: investment.payoutOn })}
							confirm={m.investment_cancel_notice()}
							variant="outline"
							fields={{ id: investment.accountId }}
						/>
					{/if}
				{/if}
			</Card.Action>
		{/if}
	</Card.Header>
	<Card.Content class="flex flex-col gap-4">
		<div class="grid gap-4 sm:grid-cols-2">
			<div class="flex flex-col">
				<span class="text-sm text-muted-foreground">{m.investment_book_value()}</span>
				<span class="text-xl font-semibold tabular-nums">{amount(investment.balance)}</span>
			</div>
			{#if open}
				<div class="flex flex-col">
					<span class="text-sm text-muted-foreground">{m.investment_estimated_value()}</span>
					<span class="text-xl font-semibold tabular-nums">
						{amount(investment.balance + investment.accruedInterest)}
					</span>
					<span class="text-xs text-muted-foreground">
						{m.investment_estimated_value_hint({ interest: amount(investment.accruedInterest) })}
					</span>
				</div>
			{/if}
		</div>
		<dl class="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 text-sm">
			{#each terms as [label, value] (label)}
				<dt class="text-muted-foreground">{label}</dt>
				<dd class="tabular-nums">{value}</dd>
			{/each}
			{#if open && investment.payoutOn !== null && investment.payoutInterest !== null}
				<dt class="text-muted-foreground">{m.investment_payout_interest()}</dt>
				<dd class="tabular-nums">{m.investment_interest_estimate({ amount: amount(investment.payoutInterest) })}</dd>
			{/if}
		</dl>
	</Card.Content>
</Card.Root>
