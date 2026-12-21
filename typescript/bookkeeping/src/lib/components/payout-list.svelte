<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, ContainedList, Link, OverflowMenu, OverflowMenuItem, Tag, Text } from 'carbon-components-svelte';
	import Money from 'carbon-icons-svelte/lib/Money.svelte';
	import NotificationOff from 'carbon-icons-svelte/lib/NotificationOff.svelte';
	import Receipt from 'carbon-icons-svelte/lib/Receipt.svelte';
	import ListRow from '#lib/components/list-row.svelte';
	import { accountLabel, exponentOf, type CurrencyView, type InvestmentView } from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { payoutPrincipal } from '#lib/investments.js';
	import { investmentKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Investments with a payout date: maturities and the withdrawals of
	 * notices, each with the principal it pays out and the interest
	 * estimated. Each names its account's page; Record and Cancel notice show
	 * when the page passes them.
	 */
	let {
		investments,
		currencies,
		memberId,
		onrecord,
		oncancel
	}: {
		investments: InvestmentView[];
		currencies: CurrencyView[];
		memberId: string;
		onrecord?: (investment: InvestmentView) => void;
		oncancel?: (investment: InvestmentView) => void;
	} = $props();

	const today = localToday();
</script>

<ContainedList>
	{#each investments as investment (investment.accountId)}
		{@const exponent = exponentOf(currencies, investment.currency)}
		{@const day = { day: investment.payoutOn ?? '' }}
		{#snippet media()}
			<Money size={20} />
		{/snippet}
		{#snippet title()}
			<Link href={resolve('/accounts/[id]', { id: investment.accountId })}>{accountLabel(investment)}</Link>
			{#if investment.ownerId !== memberId && investment.ownerName}
				<Text tag="span" type="helper-text-01" color="secondary">{investment.ownerName}</Text>
			{/if}
			{#if investment.payoutOn !== null && investment.payoutOn < today}
				<Tag type="red" size="sm">{m.recurring_overdue()}</Tag>
			{/if}
			{#if investment.autoRecord}<Tag type="outline" size="sm">{m.recurring_auto_badge()}</Tag>{/if}
		{/snippet}
		{#snippet description()}
			{investmentKindLabel(investment.kind)} ·
			{investment.kind === 'notice_deposit' ? m.investment_withdrawal_day(day) : m.investment_matures_day(day)}
		{/snippet}
		{#snippet aside()}
			<div>{formatAmount(payoutPrincipal(investment), investment.currency, exponent)}</div>
			{#if investment.payoutInterest !== null}
				<Text type="helper-text-01" color="secondary">
					{m.investment_interest_estimate({
						amount: formatAmount(investment.payoutInterest, investment.currency, exponent)
					})}
				</Text>
			{/if}
		{/snippet}
		{#snippet actions()}
			{#if onrecord}
				<Button kind="tertiary" size="small" icon={Receipt} onclick={() => onrecord(investment)}>
					{m.recurring_record()}
				</Button>
			{/if}
			{#if oncancel && investment.kind === 'notice_deposit'}
				<OverflowMenu flipped size="sm" iconDescription={m.actions()}>
					<OverflowMenuItem
						icon={NotificationOff}
						text={m.investment_cancel_notice()}
						on:click={() => oncancel(investment)}
					/>
				</OverflowMenu>
			{/if}
		{/snippet}
		<ListRow {media} {title} {description} {aside} actions={onrecord || oncancel ? actions : undefined} />
	{/each}
</ContainedList>
