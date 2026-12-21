<script lang="ts">
	import { Tag } from 'carbon-components-svelte';
	import type { TagProps } from 'carbon-components-svelte/src/Tag/Tag.svelte';
	import type { MemberStateName } from '#lib/admin.js';
	import { m } from '#lib/paraglide/messages.js';

	let { state }: { state: MemberStateName | null } = $props();

	const LABELS = {
		invited: m.member_state_invited,
		active: m.member_state_active,
		suspended: m.member_state_suspended,
		deleted: m.member_state_deleted
	};
	const TYPES: Record<MemberStateName, TagProps['type']> = {
		invited: 'blue',
		active: 'green',
		suspended: 'red',
		deleted: 'outline'
	};
</script>

{#if state !== null}
	<Tag type={TYPES[state]} size="sm">{LABELS[state]()}</Tag>
{/if}