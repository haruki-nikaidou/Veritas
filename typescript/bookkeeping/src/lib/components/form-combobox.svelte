<script lang="ts" generics="T extends string">
	import { tick } from 'svelte';
	import { computeCommandScore } from 'bits-ui';
	import { IconSelector } from '@tabler/icons-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Command from '#lib/components/ui/command/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A form field choosing one of `items` from a searchable list, submitted
	 * as `name` (none: not submitted). `id` is the trigger's, for a label's
	 * `for`. An item with the empty value is shown while nothing is chosen.
	 * A `required` choice stops the form like any required field.
	 */
	let {
		id,
		name,
		items,
		value = $bindable(),
		disabled = false,
		required = false
	}: {
		id: string;
		name?: string | undefined;
		items: { value: T; label: string }[];
		value?: T | undefined;
		disabled?: boolean;
		required?: boolean;
	} = $props();

	const chosen = $derived(items.find((item) => item.value === (value ?? '')));
	let open = $state(false);
	let trigger = $state<HTMLButtonElement | null>(null);
	// Whether the form was submitted without the required choice.
	let missed = $state(false);
	const invalid = $derived(missed && !chosen?.value);

	/** The list's own key for `item`: its value, or its label for the empty one, which the list can't key on. */
	const key = (item: { value: T; label: string }) => item.value || item.label;

	/** Search the labels only: values are IDs and codes, which the member doesn't see. */
	const filter = (_: string, search: string, keywords?: string[]) => computeCommandScore(keywords?.[0] ?? '', search);

	/** Choose `item`, and give the focus back to the trigger so the keys go on through the form. */
	async function choose(item: { value: T; label: string }) {
		value = item.value;
		open = false;
		await tick();
		trigger?.focus();
	}

	/** The form was submitted without the required choice: mark the trigger, in place of the browser's bubble. */
	function missing(event: Event) {
		event.preventDefault();
		missed = true;
		// The browser focuses the first field it reports itself; take the
		// focus only when nothing invalid has it.
		setTimeout(() => {
			if (!document.activeElement?.matches(':invalid, [aria-invalid="true"]')) trigger?.focus();
		});
	}
</script>

<div class="relative">
	{#if name !== undefined}
		<!-- What the form posts: an input, so that the browser checks a required choice; never shown or reached. -->
		<input
			{name}
			value={chosen?.value ?? ''}
			{required}
			{disabled}
			tabindex="-1"
			aria-hidden="true"
			class="sr-only"
			oninvalid={missing}
		/>
	{/if}
	<Popover.Root bind:open>
		<Popover.Trigger {id} {disabled} bind:ref={trigger}>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="outline"
					role="combobox"
					aria-expanded={open}
					aria-invalid={invalid || undefined}
					data-empty={!chosen?.value}
					class="w-full justify-between font-normal data-[empty=true]:text-muted-foreground"
				>
					<span class="truncate">{chosen?.label ?? m.combobox_placeholder()}</span>
					<IconSelector data-icon="inline-end" />
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Content class="w-(--bits-popover-anchor-width) min-w-56 p-0" align="start">
			<Command.Root {filter} value={chosen === undefined ? undefined : key(chosen)}>
				<Command.Input placeholder={m.combobox_search()} aria-label={m.combobox_search()} />
				<Command.List>
					<Command.Empty>{m.combobox_empty()}</Command.Empty>
					<Command.Group>
						{#each items as item (item.value)}
							<Command.Item
								value={key(item)}
								keywords={[item.label]}
								data-checked={item.value === (value ?? '')}
								onSelect={() => choose(item)}
							>
								<span class="truncate">{item.label}</span>
							</Command.Item>
						{/each}
					</Command.Group>
				</Command.List>
			</Command.Root>
		</Popover.Content>
	</Popover.Root>
</div>
