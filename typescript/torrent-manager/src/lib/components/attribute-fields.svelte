<script lang="ts">
	import { Button, FormGroup, TextInput } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Close from 'carbon-icons-svelte/lib/Close.svelte';
	import { untrack } from 'svelte';
	import type { RemoteFormField } from '$app/server';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A torrent's attributes as rows of a form, submitted as `field`: one
	 * `{ key, value }` per row, indexed by the row so a removed row leaves the
	 * others where they are. The rows start as `attributes`; the dialog mounts
	 * this anew each time it opens.
	 */
	let {
		field,
		attributes
	}: {
		field: { [row: number]: { key: RemoteFormField<string>; value: RemoteFormField<string> } };
		attributes: Record<string, string>;
	} = $props();

	let created = 0;
	let rows = $state(
		untrack(() => Object.entries(attributes)).map(([key, value]) => ({ id: created++, key, value }))
	);
</script>

<FormGroup legendText={m.metadata_attributes()} noMargin>
	<p class="hint">{m.metadata_attributes_hint()}</p>
	{#each rows as row (row.id)}
		<div class="row">
			<div class="key">
				<TextInput
					name={field[row.id].key.as('text').name}
					bind:value={row.key}
					maxlength={64}
					autocomplete="off"
					size="sm"
					placeholder={m.metadata_attribute_name()}
					labelText={m.metadata_attribute_name()}
					hideLabel
				/>
			</div>
			<div class="value">
				<TextInput
					name={field[row.id].value.as('text').name}
					bind:value={row.value}
					maxlength={1024}
					autocomplete="off"
					size="sm"
					placeholder={m.metadata_attribute_value()}
					labelText={m.metadata_attribute_value()}
					hideLabel
				/>
			</div>
			<Button
				kind="ghost"
				size="small"
				icon={Close}
				iconDescription={m.metadata_attribute_remove()}
				onclick={() => (rows = rows.filter((other) => other !== row))}
			/>
		</div>
	{/each}
	<Button kind="tertiary" size="small" icon={Add} onclick={() => rows.push({ id: created++, key: '', value: '' })}>
		{m.metadata_attribute_add()}
	</Button>
</FormGroup>

<style>
	.hint {
		margin-block-end: var(--cds-spacing-03);
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}

	.row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		margin-block-end: var(--cds-spacing-03);
	}

	.key {
		flex: 0 0 10rem;
	}

	.value {
		flex: 1;
		min-width: 0;
	}
</style>
