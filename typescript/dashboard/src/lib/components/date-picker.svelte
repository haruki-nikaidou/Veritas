<script lang="ts" module>
	/** Whether `text` is a calendar day written `YYYY-MM-DD`. */
	export function isDay(text: string): boolean {
		if (!/^\d{4}-\d{2}-\d{2}$/.test(text)) return false;
		const day = new Date(`${text}T00:00:00Z`);
		return !Number.isNaN(day.getTime()) && day.toISOString().startsWith(text);
	}
</script>

<script lang="ts">
	import { DatePicker, DatePickerInput } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	/**
	 * A calendar day, posted as the form field `name` written `YYYY-MM-DD`,
	 * or empty without one. The field shows and takes the day in that form
	 * too, typed or picked from the calendar. `value` is the day; `id` is the
	 * field's, for a label's `for`, or `labelText` labels it in place. Days
	 * before `min` and after `max` can't be picked. A `required` day stops
	 * the form like any required field; any other can be cleared.
	 */
	let {
		id,
		name,
		value = $bindable(''),
		required = false,
		min = '',
		max = '',
		labelText
	}: {
		id: string;
		name: string;
		value?: string;
		required?: boolean;
		min?: string;
		max?: string;
		labelText?: string | undefined;
	} = $props();

	/**
	 * A whole day typed in counts at once, not only when the field is left,
	 * so whatever hangs on it (a time beside it) follows the typing.
	 */
	function typed(event: Event) {
		const text = (event.target as HTMLInputElement).value;
		if (isDay(text)) value = text;
	}
</script>

<!-- What the form posts: the day, or nothing for text that isn't one. -->
<input type="hidden" {name} value={isDay(value) ? value : ''} />
<DatePicker
	datePickerType="single"
	dateFormat="Y-m-d"
	locale={getLocale()}
	minDate={min || null}
	maxDate={max || null}
	clearable={!required}
	clearButtonLabelText={m.date_picker_clear()}
	bind:value={() => value, (picked) => (value = String(picked))}
>
	<DatePickerInput {id} labelText={labelText ?? ''} placeholder="yyyy-mm-dd" {required} on:input={typed} />
</DatePicker>