<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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
	<Field.Field>
		<Field.FieldLabel for="record-amount">{m.tx_amount()} ({payment.currency})</Field.FieldLabel>
		<Input id="record-amount" {...record.fields.amount.as('text', amount)} inputmode="decimal" required autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="record-date">{m.tx_date()}</Field.FieldLabel>
		<DatePicker id="record-date" name={record.fields.occurred_on.as('text').name} value={payment.nextDueOn ?? ''} required />
	</Field.Field>
</FormDialog>
