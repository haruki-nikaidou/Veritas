<script lang="ts">
	import { DatePicker, DatePickerInput } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	/**
	 * A calendar day labelled `label`, posted as the form field `name`
	 * written `YYYY-MM-DD`, or empty without one. `value` is the day in that
	 * form. Days before `min` can't be picked. A `required` day stops the
	 * form like any required field; any other can be cleared.
	 */
	let {
		id,
		name,
		label,
		helperText = '',
		value = $bindable(''),
		required = false,
		min = ''
	}: {
		id: string;
		name: string;
		label: string;
		helperText?: string;
		value?: string;
		required?: boolean;
		min?: string;
	} = $props();
</script>

<DatePicker
	datePickerType="single"
	dateFormat="Y-m-d"
	bind:value={() => value, (next) => (value = String(next))}
	locale={getLocale()}
	minDate={min || null}
	clearable={!required}
	clearButtonLabelText={m.date_picker_clear()}
	calendarLabelText={m.date_picker_placeholder()}
	fullWidth
>
	<DatePickerInput {id} {name} labelText={label} {helperText} placeholder="yyyy-mm-dd" {required} autocomplete="off" />
</DatePicker>
