<script lang="ts">
	import { MenuButton, MenuDivider, MenuItem } from 'carbon-components-svelte';
	import Column from 'carbon-icons-svelte/lib/Column.svelte';
	import Reset from 'carbon-icons-svelte/lib/Reset.svelte';
	import { COLUMNS, defaultLayout, toggleColumn, type Layout } from '#lib/columns.js';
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

<MenuButton labelText={m.columns()} kind="tertiary" size="sm" intrinsicAlign="end" maxHeight="70vh">
	<svelte:fragment slot="labelChildren">
		<span class="label">
			<Column />
			<span class="text">{m.columns()}</span>
		</span>
	</svelte:fragment>
	<li role="none" class="heading">{m.columns_shown()}</li>
	{#each COLUMNS as column (column.key)}
		{@const shown = layout.columns.includes(column.key)}
		<!-- A column's item keeps the menu open: several are often chosen at once. -->
		<MenuItem
			selectable
			selected={shown}
			labelText={column.label()}
			disabled={shown && layout.columns.length === 1}
			on:click={(event) => {
				event.preventDefault();
				change(toggleColumn(layout, column.key, !shown));
			}}
		/>
	{/each}
	<MenuDivider />
	<MenuItem icon={Reset} labelText={m.columns_reset()} on:click={() => change(defaultLayout())} />
</MenuButton>

<style>
	.label {
		display: inline-flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.heading {
		padding: var(--cds-spacing-03) var(--cds-spacing-05);
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		line-height: var(--cds-label-01-line-height);
		letter-spacing: var(--cds-label-01-letter-spacing);
	}

	/* Narrow screens show the icon only; the menu button keeps its name for screen readers. */
	@media (max-width: 42rem) {
		.text {
			display: none;
		}
	}
</style>
