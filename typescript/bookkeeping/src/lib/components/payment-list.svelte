<script lang="ts">
	import { Button, ContainedList, OverflowMenu, OverflowMenuItem, Tag, Text } from 'carbon-components-svelte';
	import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
	import Receipt from 'carbon-icons-svelte/lib/Receipt.svelte';
	import SkipForward from 'carbon-icons-svelte/lib/SkipForward.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import Icon from '#lib/components/icon.svelte';
	import ListRow from '#lib/components/list-row.svelte';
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

<ContainedList>
	{#each payments as payment (payment.id)}
		{@const platform = platforms.find((p) => p.key === payment.platform)}
		{#snippet media()}
			<Icon icon={paymentIcon(payment, platforms, categories)} size="md" />
		{/snippet}
		{#snippet title()}
			<Text tag="span" type="inherit" lines={1}>{payment.name}</Text>
			{#if payment.ownerId !== memberId && payment.ownerName}
				<Text tag="span" type="helper-text-01" color="secondary">{payment.ownerName}</Text>
			{/if}
			{#if payment.nextDueOn !== null && payment.nextDueOn < today}
				<Tag type="red" size="sm">{m.recurring_overdue()}</Tag>
			{/if}
			{#if payment.public}<Tag type="gray" size="sm">{m.tx_public()}</Tag>{/if}
			{#if payment.autoRecord}<Tag type="outline" size="sm">{m.recurring_auto_badge()}</Tag>{/if}
		{/snippet}
		{#snippet description()}
			{payment.nextDueOn === null ? m.recurring_ended() : m.recurring_due({ day: payment.nextDueOn })}
			{#if schedule}· {every(payment)}{/if}
			{#if platform}· {platform.name}{/if}
		{/snippet}
		{#snippet aside()}
			{payment.amount === null
				? m.recurring_varies_short()
				: formatAmount(payment.amount, payment.currency, exponentOf(currencies, payment.currency))}
		{/snippet}
		{#snippet actions()}
			{#if payment.nextDueOn !== null}
				<Button kind="tertiary" size="small" icon={Receipt} onclick={() => onrecord(payment)}>
					{m.recurring_record()}
				</Button>
			{/if}
			<OverflowMenu flipped size="sm" iconDescription={m.actions()}>
				{#if payment.nextDueOn !== null}
					<OverflowMenuItem icon={SkipForward} text={m.recurring_skip()} on:click={() => onskip(payment)} />
				{/if}
				{#if onedit}
					<OverflowMenuItem icon={Edit} text={m.edit()} on:click={() => onedit(payment)} />
				{/if}
				{#if ondelete}
					<OverflowMenuItem danger icon={TrashCan} text={m.delete()} on:click={() => ondelete(payment)} />
				{/if}
			</OverflowMenu>
		{/snippet}
		<ListRow {media} {title} {description} {aside} actions={payment.editable ? actions : undefined} />
	{/each}
</ContainedList>
