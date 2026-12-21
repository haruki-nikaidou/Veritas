<script lang="ts">
	import { FormGroup, FormHelperText, Stack } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';
	import { dateInputValue, type WindowView } from '#lib/admin.js';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A form's `valid_from` and `valid_until` fields of a validity window, in
	 * UTC (`windowOf` in `#lib/server/admin.ts` reads them). `id` keeps their
	 * IDs apart from another window's on the page.
	 */
	let {
		id,
		fields,
		window
	}: {
		id: string;
		fields: { valid_from: RemoteFormField<string>; valid_until: RemoteFormField<string> };
		window?: WindowView | undefined;
	} = $props();
</script>

<FormGroup legendText={m.window_legend()} noMargin>
	<Stack gap={5}>
		<FormHelperText>{m.window_hint()}</FormHelperText>
		<DateTimePicker
			id="{id}-from"
			name={fields.valid_from.as('text').name}
			labelText={m.window_from()}
			value={dateInputValue(window?.validFrom)}
		/>
		<DateTimePicker
			id="{id}-until"
			name={fields.valid_until.as('text').name}
			labelText={m.window_until()}
			value={dateInputValue(window?.validUntil)}
		/>
	</Stack>
</FormGroup>