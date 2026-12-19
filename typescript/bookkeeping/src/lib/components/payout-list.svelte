<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconBellOff, IconCoins, IconDots, IconReceipt } from '@tabler/icons-svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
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

<Item.Group class="gap-2">
	{#each investments as investment (investment.accountId)}
		{@const exponent = exponentOf(currencies, investment.currency)}
		{@const day = { day: investment.payoutOn ?? '' }}
		<Item.Root variant="outline" size="sm">
			<Item.Media variant="icon"><IconCoins class="size-5" /></Item.Media>
			<Item.Content class="min-w-0">
				<Item.Title class="flex flex-wrap items-center gap-2">
					<a href={resolve('/accounts/[id]', { id: investment.accountId })} class="truncate hover:underline">
						{accountLabel(investment)}
					</a>
					{#if investment.ownerId !== memberId && investment.ownerName}
						<span class="text-xs font-normal text-muted-foreground">{investment.ownerName}</span>
					{/if}
					{#if investment.payoutOn !== null && investment.payoutOn < today}
						<Badge variant="destructive">{m.recurring_overdue()}</Badge>
					{/if}
					{#if investment.autoRecord}<Badge variant="outline">{m.recurring_auto_badge()}</Badge>{/if}
				</Item.Title>
				<Item.Description>
					{investmentKindLabel(investment.kind)} ·
					{investment.kind === 'notice_deposit' ? m.investment_withdrawal_day(day) : m.investment_matures_day(day)}
				</Item.Description>
			</Item.Content>
			<span class="flex flex-col items-end tabular-nums">
				<span>{formatAmount(payoutPrincipal(investment), investment.currency, exponent)}</span>
				{#if investment.payoutInterest !== null}
					<span class="text-xs text-muted-foreground">
						{m.investment_interest_estimate({
							amount: formatAmount(investment.payoutInterest, investment.currency, exponent)
						})}
					</span>
				{/if}
			</span>
			{#if onrecord || oncancel}
				<Item.Actions>
					{#if onrecord}
						<Button size="sm" variant="outline" onclick={() => onrecord(investment)}>
							<IconReceipt data-icon="inline-start" />{m.recurring_record()}
						</Button>
					{/if}
					{#if oncancel && investment.kind === 'notice_deposit'}
						<DropdownMenu.Root>
							<DropdownMenu.Trigger>
								{#snippet child({ props })}
									<Button {...props} variant="ghost" size="icon-sm" aria-label={m.actions()}><IconDots /></Button>
								{/snippet}
							</DropdownMenu.Trigger>
							<DropdownMenu.Content align="end">
								<DropdownMenu.Item onSelect={() => oncancel(investment)}>
									<IconBellOff />{m.investment_cancel_notice()}
								</DropdownMenu.Item>
							</DropdownMenu.Content>
						</DropdownMenu.Root>
					{/if}
				</Item.Actions>
			{/if}
		</Item.Root>
	{/each}
</Item.Group>
