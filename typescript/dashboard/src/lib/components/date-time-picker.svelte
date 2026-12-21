<script lang="ts">
	import { DatePicker, DatePickerInput, TimePicker } from 'carbon-components-svelte';
	import { isDay } from '#lib/components/date-picker.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	/**
	 * A date and time in UTC, posted as the form field `name` in the format of
	 * a `datetime-local` input (`dateOf` in `#lib/server/admin.ts` reads it),
	 * or empty without a date. The date field shows and takes `YYYY-MM-DD`,
	 * typed or picked from the calendar; the time field `HH:MM`, 24-hour.
	 * `value` is the first value in the posted format; `id` is the date
	 * field's, for a label's `for`, or `labelText` labels it in place.
	 * Unless `required`, the date can be cleared.
	 */
	let {
		id,
		name,
		value = '',
		required = false,
		labelText
	}: { id: string; name: string; value?: string; required?: boolean; labelText?: string | undefined } = $props();

	// Follow `value` when the page hands a new one; picking overrides it until then.
	let day = $derived(value === '' ? '' : value.slice(0, 10));
	let time = $derived(value === '' ? '00:00' : value.slice(11, 16));
	const posted = $derived(isDay(day) ? `${day}T${time || '00:00'}` : '');

	/**
	 * A whole date typed in counts at once, not only when the field is left,
	 * so the time beside it opens to the typing.
	 */
	function typed(event: Event) {
		const text = (event.target as HTMLInputElement).value;
		if (isDay(text)) day = text;
	}
</script>

<input type="hidden" {name} value={posted} />
<div class="fields">
	<DatePicker
		datePickerType="single"
		dateFormat="Y-m-d"
		locale={getLocale()}
		clearable={!required}
		clearButtonLabelText={m.date_picker_clear()}
		bind:value={() => day, (picked) => (day = String(picked))}
	>
		<DatePickerInput {id} labelText={labelText ?? ''} placeholder="yyyy-mm-dd" {required} on:input={typed} />
	</DatePicker>
	<TimePicker
		labelText={m.date_picker_time()}
		hideLabel
		placeholder="hh:mm"
		pattern="([01][0-9]|2[0-3]):[0-5][0-9]"
		title={m.date_picker_time()}
		disabled={!isDay(day)}
		bind:value={time}
	/>
</div>

<style>
	/* The time's label is hidden: line it up with the date field, not the date's label. */
	.fields {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>