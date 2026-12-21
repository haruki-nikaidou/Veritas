<script lang="ts">
	import { FormGroup, TextInput } from 'carbon-components-svelte';
	import Icon from '#lib/components/icon.svelte';
	import { searchIcons } from '#lib/icons.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Choose a `tabler` icon, labelled `label`, submitted as `name` (`tabler:<name>`). */
	let { name, label, value = $bindable('tabler:dots') }: { name: string; label: string; value?: string } = $props();

	let search = $state('');
	let query = $state('');

	// Search once typing pauses.
	$effect(() => {
		const next = search;
		const timer = setTimeout(() => (query = next), 200);
		return () => clearTimeout(timer);
	});

	const results = $derived(searchIcons({ prefix: 'tabler', query }));
</script>

<FormGroup legendText={label} noMargin>
	<div class="picker">
		<div class="search">
			<span class="preview"><Icon icon={value} size="md" /></span>
			<TextInput
				bind:value={search}
				labelText={m.icon_search()}
				hideLabel
				placeholder={m.icon_search()}
				autocomplete="off"
			/>
		</div>
		<div class="grid" role="listbox" aria-label={m.icon_choose()}>
			{#each results.current ?? [] as icon (icon)}
				{@const full = `tabler:${icon}`}
				<button
					type="button"
					role="option"
					aria-selected={value === full}
					title={icon}
					class:selected={value === full}
					onclick={() => (value = full)}
				>
					<Icon icon={full} size="md" />
				</button>
			{:else}
				<p class="none">{results.loading ? m.loading() : m.icon_none()}</p>
			{/each}
		</div>
		<input type="hidden" {name} {value} />
	</div>
</FormGroup>

<style>
	.picker {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-03);
	}

	.search {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.search :global(.bx--form-item) {
		flex: 1;
	}

	.preview {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		justify-content: center;
		inline-size: var(--cds-spacing-08);
		block-size: var(--cds-spacing-08);
		border: 1px solid var(--cds-border-subtle);
	}

	.grid {
		display: grid;
		grid-template-columns: repeat(8, minmax(0, 1fr));
		gap: var(--cds-spacing-02);
		max-block-size: 10rem;
		overflow-y: auto;
		padding: var(--cds-spacing-02);
		border: 1px solid var(--cds-border-subtle);
	}

	.grid button {
		display: flex;
		aspect-ratio: 1;
		align-items: center;
		justify-content: center;
		border: none;
		background: none;
		color: var(--cds-icon-primary);
		cursor: pointer;
	}

	.grid button:hover {
		background-color: var(--cds-layer-hover);
	}

	.grid button:focus-visible {
		outline: 2px solid var(--cds-focus);
		outline-offset: -2px;
	}

	.grid button.selected {
		background-color: var(--cds-interactive);
		color: var(--cds-icon-on-color);
	}

	.none {
		grid-column: 1 / -1;
		padding: var(--cds-spacing-03);
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
	}
</style>
