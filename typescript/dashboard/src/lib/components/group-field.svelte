<script lang="ts">
	import { FormGroup } from 'carbon-components-svelte';
	import type { TreeGroup } from '#lib/admin.js';
	import GroupPicker from '#lib/components/group-picker.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A form field that holds a group picked from the tree, as the hidden
	 * input `name` (empty for the top level, or before a pick).
	 */
	let {
		name,
		label,
		group = null,
		allowTop = false,
		exclude
	}: {
		name: string;
		label: string;
		group?: TreeGroup | null;
		allowTop?: boolean;
		exclude?: string | undefined;
	} = $props();

	let picked = $state<{ group: TreeGroup | null } | null>(null);
	const current = $derived(picked === null ? group : picked.group);
</script>

<FormGroup legendText={label} noMargin>
	<div class="row">
		<span class:unset={current === null}>
			{current === null ? (allowTop ? m.group_picker_top() : m.group_picker_none()) : current.name}
		</span>
		<GroupPicker label={m.group_picker_choose()} {allowTop} {exclude} onselect={(chosen) => (picked = { group: chosen })} />
	</div>
	<input type="hidden" {name} value={current?.id ?? ''} />
</FormGroup>

<style>
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-05);
		font-size: var(--cds-body-compact-01-font-size);
	}

	.unset {
		color: var(--cds-text-secondary);
	}
</style>