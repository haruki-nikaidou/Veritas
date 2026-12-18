<script lang="ts">
	import { IconDots, IconPencil, IconPlayerSkipForward, IconReceipt, IconTrash } from '@tabler/icons-svelte';
	import Icon from '#lib/components/icon.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import {
		exponentOf,
		paymentIcon,
		type CategoryView,
		type CurrencyView,
		type IntervalUnit,
		type Platform,
		type RecurringView
	} from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Recurring payments, each with what it costs and when it is due. Record
	 * and Skip show for an editable payment that is due; Edit and Delete when
	 * the page passes them.
	 */
	let {
		payments,
		platforms,
		categories,
		currencies,
		memberId,
		schedule = false,
		onrecord,
		onskip,
		onedit,
		ondelete
	}: {
		payments: RecurringView[];
		platforms: Platform[];
		categories: CategoryView[];
		currencies: CurrencyView[];
		memberId: string;
		/** Show how often each one comes due. */
		schedule?: boolean;
		onrecord: (payment: RecurringView) => void;
		onskip: (payment: RecurringView) => void;
		onedit?: (payment: RecurringView) => void;
		ondelete?: (payment: RecurringView) => void;
	} = $props();

	const today = localToday();

	const EVERY: Record<IntervalUnit, [() => string, (count: { count: number }) => string]> = {
		day: [m.unit_daily, m.unit_every_days],
		week: [m.unit_weekly, m.unit_every_weeks],
		month: [m.unit_monthly, m.unit_every_months],
		year: [m.unit_yearly, m.unit_every_years]
	};

	function every(payment: RecurringView): string {
		const [one, many] = EVERY[payment.intervalUnit];
		return payment.intervalCount === 1 ? one() : many({ count: payment.intervalCount });
	}
</script>

<Item.Group class="gap-2">
	{#each payments as payment (payment.id)}
		{@const platform = platforms.find((p) => p.key === payment.platform)}
		<Item.Root variant="outline" size="sm">
			<Item.Media variant="icon">
				<Icon icon={paymentIcon(payment, platforms, categories)} class="size-5" />
			</Item.Media>
			<Item.Content class="min-w-0">
				<Item.Title class="flex flex-wrap items-center gap-2">
					<span class="truncate">{payment.name}</span>
					{#if payment.ownerId !== memberId && payment.ownerName}
						<span class="text-xs font-normal text-muted-foreground">{payment.ownerName}</span>
					{/if}
					{#if payment.nextDueOn !== null && payment.nextDueOn < today}
						<Badge variant="destructive">{m.recurring_overdue()}</Badge>
					{/if}
					{#if payment.public}<Badge variant="secondary">{m.tx_public()}</Badge>{/if}
					{#if payment.autoRecord}<Badge variant="outline">{m.recurring_auto_badge()}</Badge>{/if}
				</Item.Title>
				<Item.Description>
					{payment.nextDueOn === null ? m.recurring_ended() : m.recurring_due({ day: payment.nextDueOn })}
					{#if schedule}· {every(payment)}{/if}
					{#if platform}· {platform.name}{/if}
				</Item.Description>
			</Item.Content>
			<span class="tabular-nums">
				{payment.amount === null
					? m.recurring_varies_short()
					: formatAmount(payment.amount, payment.currency, exponentOf(currencies, payment.currency))}
			</span>
			{#if payment.editable}
				<Item.Actions>
					{#if payment.nextDueOn !== null}
						<Button size="sm" variant="outline" onclick={() => onrecord(payment)}>
							<IconReceipt data-icon="inline-start" />{m.recurring_record()}
						</Button>
					{/if}
					<DropdownMenu.Root>
						<DropdownMenu.Trigger>
							{#snippet child({ props })}
								<Button {...props} variant="ghost" size="icon-sm" aria-label={m.actions()}><IconDots /></Button>
							{/snippet}
						</DropdownMenu.Trigger>
						<DropdownMenu.Content align="end">
							{#if payment.nextDueOn !== null}
								<DropdownMenu.Item onSelect={() => onskip(payment)}>
									<IconPlayerSkipForward />{m.recurring_skip()}
								</DropdownMenu.Item>
							{/if}
							{#if onedit}
								<DropdownMenu.Item onSelect={() => onedit(payment)}><IconPencil />{m.edit()}</DropdownMenu.Item>
							{/if}
							{#if ondelete}
								<DropdownMenu.Item variant="destructive" onSelect={() => ondelete(payment)}>
									<IconTrash />{m.delete()}
								</DropdownMenu.Item>
							{/if}
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				</Item.Actions>
			{/if}
		</Item.Root>
	{/each}
</Item.Group>
