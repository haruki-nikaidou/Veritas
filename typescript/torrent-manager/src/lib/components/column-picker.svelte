<script lang="ts">
	import { IconColumns3, IconRestore } from '@tabler/icons-svelte';
	import { COLUMNS, defaultLayout, toggleColumn, type Layout } from '#lib/columns.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The menu choosing the columns the torrent list shows; the last one
	 * shown stays. `onlayout` hears of each change.
	 */
	let { layout = $bindable(), onlayout }: { layout: Layout; onlayout: (layout: Layout) => void } = $props();

	function change(next: Layout) {
		layout = next;
		onlayout(next);
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="outline" size="sm" aria-label={m.columns()}>
				<IconColumns3 data-icon="inline-start" />
				<span class="max-sm:sr-only">{m.columns()}</span>
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="min-w-56">
		<DropdownMenu.Group>
			<DropdownMenu.Label>{m.columns_shown()}</DropdownMenu.Label>
			{#each COLUMNS as column (column.key)}
				{@const shown = layout.columns.includes(column.key)}
				<DropdownMenu.CheckboxItem
					checked={shown}
					disabled={shown && layout.columns.length === 1}
					onCheckedChange={(checked) => change(toggleColumn(layout, column.key, checked))}
				>
					{column.label()}
				</DropdownMenu.CheckboxItem>
			{/each}
		</DropdownMenu.Group>
		<DropdownMenu.Separator />
		<DropdownMenu.Group>
			<DropdownMenu.Item onSelect={() => change(defaultLayout())}>
				<IconRestore />
				{m.columns_reset()}
			</DropdownMenu.Item>
		</DropdownMenu.Group>
	</DropdownMenu.Content>
</DropdownMenu.Root>
