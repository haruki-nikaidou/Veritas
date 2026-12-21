<script lang="ts">
	import { Link, Tag } from 'carbon-components-svelte';
	import { resolve } from '$app/paths';
	import type { SubjectView } from '#lib/admin.js';
	import { m } from '#lib/paraglide/messages.js';

	/** A member, linked to its admin page, or a service account. */
	let { subject }: { subject: SubjectView | null } = $props();
</script>

{#if subject === null}
	<span class="gone">{m.subject_gone()}</span>
{:else if subject.kind === 'member'}
	<Link href={resolve('/(admin)/admin/members/[id]', { id: subject.id })}>{subject.name}</Link>
{:else}
	<span class="account">
		<span>{subject.name}</span>
		<Tag type="outline" size="sm">{m.subject_service_account()}</Tag>
	</span>
{/if}

<style>
	.gone {
		color: var(--cds-text-secondary);
	}

	.account {
		display: inline-flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}
</style>