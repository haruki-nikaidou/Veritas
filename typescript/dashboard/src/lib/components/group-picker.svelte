<script lang="ts">
	import { Button, ComposedModal, ModalBody, ModalHeader, Portal } from 'carbon-components-svelte';
	import type { TreeGroup } from '#lib/admin.js';
	import GroupTreeLevel from '#lib/components/group-tree-level.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A button that opens the tree of groups to pick one from. `onselect`
	 * gets the group, or `null` for "the top level" when `allowTop`; the
	 * group `exclude` and everything under it can't be picked.
	 */
	let {
		label,
		allowTop = false,
		exclude,
		onselect
	}: {
		label: string;
		allowTop?: boolean;
		exclude?: string | undefined;
		onselect: (group: TreeGroup | null) => void;
	} = $props();

	let open = $state(false);

	function pick(group: TreeGroup | null) {
		onselect(group);
		open = false;
	}
</script>

<Button kind="tertiary" size="small" onclick={() => (open = true)}>{label}</Button>
<!--
	In a portal: the picker is often inside another modal (a form dialog),
	whose container would clip a modal drawn inside it, and whose form its
	buttons would belong to.
-->
<Portal>
	<ComposedModal bind:open lazy size="sm">
		<ModalHeader title={m.group_picker_title()} iconDescription={m.dialog_close()} />
		<ModalBody>
			{#if allowTop}
				<Button kind="tertiary" size="small" onclick={() => pick(null)}>{m.group_picker_top()}</Button>
			{/if}
			{#if open}
				<ul>
					<GroupTreeLevel parentId={null} {exclude}>
						{#snippet item(group)}
							<Button kind="ghost" size="small" onclick={() => pick(group)}>{group.name}</Button>
						{/snippet}
					</GroupTreeLevel>
				</ul>
			{/if}
		</ModalBody>
	</ComposedModal>
</Portal>

<style>
	ul {
		margin-block-start: var(--cds-spacing-05);
	}
</style>