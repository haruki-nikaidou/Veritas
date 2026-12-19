<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { InvestmentView } from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { withdrawalDay } from '#lib/investments.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Give notice on the notice deposit `investment`: a withdrawal of some
	 * or all of it, replacing a pending one. Posts to the page's
	 * `giveNotice` action.
	 */
	let { investment, open = $bindable(false) }: { investment: InvestmentView; open?: boolean } = $props();

	let noticeOn = $state(localToday());
	const withdrawal = $derived(
		/^\d{4}-\d{2}-\d{2}$/.test(noticeOn)
			? withdrawalDay(noticeOn, investment.noticeDays, investment.openedOn, investment.minHoldDays)
			: null
	);
</script>

<FormDialog
	action="?/giveNotice"
	label={m.investment_give_notice()}
	title={m.investment_give_notice()}
	description={investment.payoutOn === null ? undefined : m.investment_notice_replaces({ day: investment.payoutOn })}
	submit={m.investment_give_notice()}
	fields={{ id: investment.accountId, currency: investment.currency }}
	bind:open
>
	<Field.Field>
		<Field.FieldLabel for="notice-on">{m.investment_notice_on()}</Field.FieldLabel>
		<DatePicker id="notice-on" name="notice_on" bind:value={noticeOn} required />
		{#if withdrawal !== null}
			<Field.FieldDescription>{m.investment_notice_withdrawal({ day: withdrawal })}</Field.FieldDescription>
		{/if}
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="notice-amount">{m.investment_notice_amount()} ({investment.currency})</Field.FieldLabel>
		<Input id="notice-amount" name="amount" inputmode="decimal" autocomplete="off" />
		<Field.FieldDescription>{m.investment_notice_amount_hint()}</Field.FieldDescription>
	</Field.Field>
</FormDialog>
