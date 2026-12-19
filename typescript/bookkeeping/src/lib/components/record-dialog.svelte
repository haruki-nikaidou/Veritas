<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { exponentOf, type CurrencyView, type RecurringView } from '#lib/books.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { paymentsPath } from '#lib/paths.js';

	/** Record `payment`'s due occurrence as a transaction. Posts to its kind's page. */
	let {
		payment,
		currencies,
		open = $bindable(false)
	}: { payment: RecurringView; currencies: CurrencyView[]; open?: boolean } = $props();

	const amount = $derived(
		payment.amount === null ? '' : decimalOf(payment.amount, exponentOf(currencies, payment.currency))
	);
</script>

<FormDialog
	action={`${paymentsPath(payment.kind)}?/record`}
	title={m.recurring_record_title({ name: payment.name })}
	submit={m.recurring_record()}
	fields={{ id: payment.id, due_on: payment.nextDueOn ?? '', currency: payment.currency }}
	bind:open
>
	<Field.Field>
		<Field.FieldLabel for="record-amount">{m.tx_amount()} ({payment.currency})</Field.FieldLabel>
		<Input id="record-amount" name="amount" value={amount} inputmode="decimal" required autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="record-date">{m.tx_date()}</Field.FieldLabel>
		<DatePicker id="record-date" name="occurred_on" value={payment.nextDueOn ?? ''} required />
	</Field.Field>
</FormDialog>
