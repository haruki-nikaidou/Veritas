<script lang="ts">
	import { DataTable, Heading, Stack, Tag } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { revokeOtherSessions, revokeSession, sessions } from '#lib/sessions.remote.js';

	const list = $derived(await sessions());

	const headers: DataTableHeader<(typeof list)[number]>[] = [
		{ key: 'device', value: m.sessions_device() },
		{ key: 'ip', value: m.sessions_ip() },
		{ key: 'lastSeenAt', value: m.sessions_last_seen() },
		{ key: 'createdAt', value: m.created_at() },
		{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
	];
</script>

<PageTitle parts={[m.sessions_title()]} />

<Stack gap={6}>
	<div class="title-row">
		<Heading type="heading-04">{m.sessions_title()}</Heading>
		{#if list.some((session) => !session.current)}
			<ConfirmForm
				form={revokeOtherSessions}
				label={m.sessions_revoke_others()}
				title={m.sessions_revoke_others_title()}
				description={m.sessions_revoke_others_description()}
				kind="tertiary"
				success={(result) => m.sessions_revoked_others({ count: result.revoked })}
			/>
		{/if}
	</div>

	<DataTable {headers} rows={list}>
		<svelte:fragment slot="cell" let:row let:cell>
			{#if cell.key === 'device'}
				<span class="device">
					<span class="name">{row.device}</span>
					{#if row.current}
						<Tag size="sm" type="blue">{m.sessions_this_device()}</Tag>
					{/if}
				</span>
			{:else if cell.key === 'ip'}
				<span class="muted">{row.ip ?? ''}</span>
			{:else if cell.key === 'lastSeenAt'}
				<span class="muted">{row.lastSeenAt ? formatDate(row.lastSeenAt) : ''}</span>
			{:else if cell.key === 'createdAt'}
				<span class="muted">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
			{:else}
				{@const revoke = revokeSession.for(row.id)}
				{#if row.current}
					<ConfirmForm
						form={revoke}
						label={m.sessions_sign_out()}
						title={m.sessions_sign_out_title()}
						description={m.sessions_sign_out_description()}
					>
						<input {...revoke.fields.current.as('hidden', 'true')} />
					</ConfirmForm>
				{:else}
					<ConfirmForm
						form={revoke}
						label={m.sessions_revoke()}
						title={m.sessions_revoke_title()}
						description={m.sessions_revoke_description({ device: row.device })}
						success={() => m.sessions_revoked()}
					>
						<input {...revoke.fields.current.as('hidden', 'false')} />
					</ConfirmForm>
				{/if}
			{/if}
		</svelte:fragment>
	</DataTable>
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.device {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.muted {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}
</style>
