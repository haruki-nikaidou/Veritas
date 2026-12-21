<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { exponentOf, type CurrencyView, type RecurringView } from '#lib/books.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { recordPayment } from '#lib/scheduled.remote.js';

	/** Record `payment`'s due occurrence as a transaction. */
	let {
		payment,
		currencies,
		open = $bindable(false)
	}: { payment: RecurringView; currencies: CurrencyView[]; open?: boolean } = $props();

	const record = $derived(recordPayment.for(payment.id));
	const amount = $derived(
		payment.amount === null ? '' : decimalOf(payment.amount, exponentOf(currencies, payment.currency))
	);
</script>

<FormDialog
	form={record}
	title={m.recurring_record_title({ name: payment.name })}
	submit={m.recurring_record()}
	success={() => m.done_payment_recorded()}
	bind:open
>
	<input {...record.fields.due_on.as('hidden', payment.nextDueOn ?? '')} />
	<input {...record.fields.currency.as('hidden', payment.currency)} />
	<TextInput
		id="record-amount"
		{...record.fields.amount.as('text', amount)}
		labelText="{m.tx_amount()} ({payment.currency})"
		inputmode="decimal"
		required
		autocomplete="off"
	/>
	<DatePicker
		id="record-date"
		name={record.fields.occurred_on.as('text').name}
		label={m.tx_date()}
		value={payment.nextDueOn ?? ''}
		required
	/>
</FormDialog>
