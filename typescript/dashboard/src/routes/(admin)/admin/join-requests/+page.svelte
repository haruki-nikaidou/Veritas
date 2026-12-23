<script lang="ts">
	import { DataTable, EmptyState, Link, Stack } from 'carbon-components-svelte';
	import UserFollow from 'carbon-icons-svelte/lib/UserFollow.svelte';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import {
		approveJoinRequest,
		joinRequestGroup,
		joinRequests,
		rejectJoinRequest
	} from '#lib/join-requests.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const groupId = $derived(page.url.searchParams.get('group') || null);
	const group = $derived(await joinRequestGroup(groupId));

	type Request = Awaited<ReturnType<typeof joinRequests>>['groups'][number]['requests'][number];

	const headers = [
		{ key: 'name', value: m.members_name() },
		{ key: 'createdAt', value: m.join_request_requested_at() },
		{ key: 'expiresAt', value: m.join_request_expires_at() },
		{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
	] as const;

	function rowsOf(requests: Request[]) {
		const rows: (Request & { id: string })[] = [];
		for (const request of requests) rows.push({ ...request, id: request.memberId });
		return rows;
	}
</script>

<PageTitle parts={[group === null ? m.admin_join_requests() : m.join_requests_of({ group: group.name }), m.nav_admin()]} />

<Stack gap={7}>
	<Stack gap={2}>
		<h1>{group === null ? m.admin_join_requests() : m.join_requests_of({ group: group.name })}</h1>
		{#if group !== null}
			<div>
				<Link href={resolve('/(admin)/admin/join-requests')}>{m.join_requests_all()}</Link>
			</div>
		{/if}
	</Stack>

	<Deferred value={joinRequests({ groupId, pageToken: page.url.searchParams.get('page') ?? '' })}>
		{#snippet children({ groups, nextPage })}
			<Stack gap={9}>
				{#if groups.every((listed) => listed.requests.length === 0)}
					<EmptyState titleText={m.join_requests_none()} headingLevel={2}>
						<svelte:fragment slot="illustration"><UserFollow size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					{#each groups as listed (listed.id)}
						<section>
							<Stack gap={5}>
								{#if group === null}
									<h2>
										<Link href={resolve('/(admin)/admin/groups/[id]', { id: listed.id })}>{listed.name}</Link>
									</h2>
								{/if}
								<DataTable {headers} rows={rowsOf(listed.requests)} size="short">
									<svelte:fragment slot="cell" let:row={request} let:cell>
										{#if cell.key === 'name'}
											<Link href={resolve('/(admin)/admin/members/[id]', { id: request.memberId })}>{request.name}</Link>
										{:else if cell.key === 'createdAt'}
											<span class="muted">{request.createdAt ? formatDate(request.createdAt) : ''}</span>
										{:else if cell.key === 'expiresAt'}
											<span class="muted">{request.expiresAt ? formatDate(request.expiresAt) : ''}</span>
										{:else}
											{@const key = `${listed.id}:${request.memberId}`}
											{@const approve = approveJoinRequest.for(key)}
											{@const reject = rejectJoinRequest.for(key)}
											<div class="actions">
												<FormDialog
													form={approve}
													label={m.join_request_approve()}
													title={m.join_request_approve_title({ name: request.name, group: listed.name })}
													description={m.join_request_approve_description()}
													submit={m.join_request_approve()}
													success={(result) => m.join_request_approved({ name: result.approved })}
													kind="primary"
												>
													<input {...approve.fields.group_id.as('hidden', listed.id)} />
													<input {...approve.fields.member_id.as('hidden', request.memberId)} />
													<WindowFields id="approve-{listed.id}-{request.memberId}" fields={approve.fields} />
												</FormDialog>
												<ConfirmForm
													form={reject}
													label={m.join_request_reject()}
													title={m.join_request_reject_title({ name: request.name, group: listed.name })}
													description={m.join_request_reject_description()}
													success={(result) => m.join_request_rejected({ name: result.rejected })}
													kind="danger-ghost"
												>
													<input {...reject.fields.group_id.as('hidden', listed.id)} />
													<input {...reject.fields.member_id.as('hidden', request.memberId)} />
												</ConfirmForm>
											</div>
										{/if}
									</svelte:fragment>
								</DataTable>
								{#if listed.more}
									<div>
										<Link href={`${resolve('/(admin)/admin/join-requests')}?group=${listed.id}`}>
											{m.join_requests_more()}
										</Link>
									</div>
								{/if}
							</Stack>
						</section>
					{/each}
				{/if}
				<Pager next={nextPage} />
			</Stack>
		{/snippet}
	</Deferred>
</Stack>

<style>
	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	h2 :global(.bx--link) {
		font: inherit;
	}

	.muted {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
