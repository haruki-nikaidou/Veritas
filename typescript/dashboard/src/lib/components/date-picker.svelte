<script lang="ts">
	import { tick } from 'svelte';
	import { DateFormatter, parseDate, type DateValue } from '@internationalized/date';
	import { IconCalendar, IconX } from '@tabler/icons-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Calendar } from '#lib/components/ui/calendar/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	/**
	 * A calendar day, posted as the form field `name` written `YYYY-MM-DD`,
	 * or empty without one. `value` is the day in that form; `id` is the
	 * button's, for its label. Days before `min` and after `max` can't be
	 * picked. A `required` day stops the form like any required field; any
	 * other can be cleared.
	 */
	let {
		id,
		name,
		value = $bindable(''),
		required = false,
		min = '',
		max = ''
	}: { id: string; name: string; value?: string; required?: boolean; min?: string; max?: string } = $props();

	/** The day `text` writes; none unless it is a `YYYY-MM-DD` the calendar has. */
	function dayOf(text: string): DateValue | undefined {
		if (!/^\d{4}-\d{2}-\d{2}$/.test(text)) return undefined;
		try {
			return parseDate(text);
		} catch {
			return undefined;
		}
	}

	const THIS_YEAR = new Date().getFullYear();

	const date = $derived(dayOf(value));
	const earliest = $derived(dayOf(min));
	const latest = $derived(dayOf(max));
	/** The years the calendar offers: those of the bounds, else a lifetime back and ten ahead. */
	const years = $derived.by(() => {
		const first = earliest?.year ?? THIS_YEAR - 100;
		const last = latest?.year ?? THIS_YEAR + 10;
		return Array.from({ length: Math.max(last - first + 1, 1) }, (_, index) => first + index);
	});
	const format = $derived(new DateFormatter(getLocale(), { dateStyle: 'medium', timeZone: 'UTC' }));
	let open = $state(false);
	let calendar = $state<HTMLElement | null>(null);
	// Whether the form was submitted without the required day.
	let missed = $state(false);
	const invalid = $derived(missed && date === undefined);

	/**
	 * The calendar's day changed. It reports none when the day it shows is
	 * chosen again, and when it is made without a day: the day stays then,
	 * and only the clear button takes it away.
	 */
	function pick(picked: DateValue | undefined) {
		if (picked === undefined) return;
		value = picked.toString();
		open = false;
	}

	/** A click in the calendar: on a day that can be chosen, the same one included, it is done. */
	function chosen(event: MouseEvent) {
		const day = event.target instanceof Element ? event.target.closest('[data-bits-day]') : null;
		if (day !== null && !day.hasAttribute('data-disabled') && !day.hasAttribute('data-unavailable')) open = false;
	}

	/**
	 * The calendar opened: once it is drawn, focus the day it shows (the
	 * one its arrow keys start from) in place of the first button, so the
	 * keys work at once.
	 */
	async function focusDay(event: Event) {
		event.preventDefault();
		await tick();
		(calendar?.querySelector<HTMLElement>('[data-bits-day][tabindex="0"]') ?? calendar)?.focus();
	}

	/** The form was submitted without the required day: mark the button, in place of the browser's bubble. */
	function missing(event: Event) {
		event.preventDefault();
		missed = true;
		// The browser focuses the first field it reports itself; take the
		// focus only when nothing invalid has it.
		setTimeout(() => {
			if (!document.activeElement?.matches(':invalid, [aria-invalid="true"]')) document.getElementById(id)?.focus();
		});
	}
</script>

<div class="relative flex gap-2">
	<!-- What the form posts: an input, so that the browser checks a required day; never shown or reached. -->
	<input
		{name}
		value={date?.toString() ?? ''}
		{required}
		tabindex="-1"
		aria-hidden="true"
		class="sr-only"
		oninvalid={missing}
	/>
	<Popover.Root bind:open>
		<Popover.Trigger {id}>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="outline"
					aria-invalid={invalid || undefined}
					data-empty={date === undefined}
					class="min-w-0 flex-1 justify-between font-normal data-[empty=true]:text-muted-foreground"
				>
					<span class="truncate">
						{date === undefined ? m.date_picker_placeholder() : format.format(date.toDate('UTC'))}
					</span>
					<IconCalendar data-icon="inline-end" />
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Content
			bind:ref={calendar}
			class="w-auto overflow-hidden p-0"
			align="start"
			onOpenAutoFocus={focusDay}
			onclick={chosen}
		>
			<Calendar
				type="single"
				bind:value={() => date, pick}
				locale={getLocale()}
				captionLayout="dropdown"
				{years}
				minValue={earliest}
				maxValue={latest}
			/>
		</Popover.Content>
	</Popover.Root>
	{#if !required && date !== undefined}
		<Button variant="ghost" size="icon" aria-label={m.date_picker_clear()} onclick={() => (value = '')}>
			<IconX />
		</Button>
	{/if}
</div>
