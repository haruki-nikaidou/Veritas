<script lang="ts">
	import { DataTable } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import { formatDate, type SubjectView } from '#lib/admin.js';
	import { actionLabel } from '#lib/audit.js';
	import SubjectName from '#lib/components/subject-name.svelte';
	import { m } from '#lib/paraglide/messages.js';

	interface AuditRecord {
		id: string;
		occurredAt: string;
		action: string;
		actor: SubjectView | null;
		subject: SubjectView | null;
		ip: string | null;
		device: string;
		details: string;
	}

	/** Audit records, newest first; actor and subject columns only when `showSubjects`. */
	let { records, showSubjects }: { records: AuditRecord[]; showSubjects: boolean } = $props();

	const headers = $derived.by(() => {
		const all: DataTableHeader<AuditRecord>[] = [
			{ key: 'occurredAt', value: m.audit_when() },
			{ key: 'action', value: m.audit_action() },
			{ key: 'actor', value: m.audit_actor() },
			{ key: 'subject', value: m.audit_subject() },
			{ key: 'ip', value: m.audit_ip() },
			{ key: 'device', value: m.audit_device() },
			{ key: 'details', value: m.audit_details() }
		];
		return showSubjects ? all : all.filter(({ key }) => key !== 'actor' && key !== 'subject');
	});
</script>

<DataTable {headers} rows={records} size="short">
	<svelte:fragment slot="cell" let:row let:cell>
		{#if cell.key === 'occurredAt'}
			<span class="when">{formatDate(new Date(row.occurredAt))}</span>
		{:else if cell.key === 'action'}
			{actionLabel(row.action)}
		{:else if cell.key === 'actor'}
			<!-- No actor: the system or an operator's CLI; no subject: none concerned. -->
			{#if row.actor}<SubjectName subject={row.actor} />{:else}
				<span class="muted">{m.audit_system()}</span>
			{/if}
		{:else if cell.key === 'subject'}
			{#if row.subject}<SubjectName subject={row.subject} />{/if}
		{:else if cell.key === 'details'}
			<code class="details">{row.details}</code>
		{:else}
			<span class="muted">{cell.value ?? ''}</span>
		{/if}
	</svelte:fragment>
</DataTable>

<style>
	.when {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}

	.muted {
		color: var(--cds-text-secondary);
	}

	.details {
		display: block;
		max-width: 20rem;
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		overflow-wrap: anywhere;
	}
</style>