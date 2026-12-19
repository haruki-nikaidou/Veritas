<script lang="ts">
	import { IconPlus, IconX } from '@tabler/icons-svelte';
	import { untrack } from 'svelte';
	import type { RemoteFormField } from '$app/server';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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

<Field.FieldSet>
	<Field.FieldLegend variant="label">{m.metadata_attributes()}</Field.FieldLegend>
	<Field.FieldDescription>{m.metadata_attributes_hint()}</Field.FieldDescription>
	{#each rows as row (row.id)}
		<div class="flex items-center gap-2">
			<Input
				name={field[row.id].key.as('text').name}
				bind:value={row.key}
				maxlength={64}
				autocomplete="off"
				placeholder={m.metadata_attribute_name()}
				aria-label={m.metadata_attribute_name()}
				class="w-40"
			/>
			<Input
				name={field[row.id].value.as('text').name}
				bind:value={row.value}
				maxlength={1024}
				autocomplete="off"
				placeholder={m.metadata_attribute_value()}
				aria-label={m.metadata_attribute_value()}
			/>
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={m.metadata_attribute_remove()}
				onclick={() => (rows = rows.filter((other) => other !== row))}
			>
				<IconX />
			</Button>
		</div>
	{/each}
	<Button
		variant="outline"
		size="sm"
		class="self-start"
		onclick={() => rows.push({ id: created++, key: '', value: '' })}
	>
		<IconPlus data-icon="inline-start" />
		{m.metadata_attribute_add()}
	</Button>
</Field.FieldSet>
