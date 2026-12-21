<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import type { InvestmentView } from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { withdrawalDay } from '#lib/investments.js';
	import { giveNotice } from '#lib/investments.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Give notice on the notice deposit `investment`: a withdrawal of some
	 * or all of it, replacing a pending one.
	 */
	let { investment, open = $bindable(false) }: { investment: InvestmentView; open?: boolean } = $props();

	const notice = $derived(giveNotice.for(investment.accountId));
	let noticeOn = $state(localToday());
	const withdrawal = $derived(
		/^\d{4}-\d{2}-\d{2}$/.test(noticeOn)
			? withdrawalDay(noticeOn, investment.noticeDays, investment.openedOn, investment.minHoldDays)
			: null
	);
</script>

<FormDialog
	form={notice}
	label={m.investment_give_notice()}
	title={m.investment_give_notice()}
	description={investment.payoutOn === null ? undefined : m.investment_notice_replaces({ day: investment.payoutOn })}
	submit={m.investment_give_notice()}
	success={() => m.done_notice_given()}
	bind:open
>
	<input {...notice.fields.currency.as('hidden', investment.currency)} />
	<DatePicker
		id="notice-on"
		name={notice.fields.notice_on.as('text').name}
		label={m.investment_notice_on()}
		helperText={withdrawal === null ? '' : m.investment_notice_withdrawal({ day: withdrawal })}
		bind:value={noticeOn}
		required
	/>
	<TextInput
		id="notice-amount"
		{...notice.fields.amount.as('text')}
		labelText="{m.investment_notice_amount()} ({investment.currency})"
		helperText={m.investment_notice_amount_hint()}
		inputmode="decimal"
		autocomplete="off"
	/>
</FormDialog>
