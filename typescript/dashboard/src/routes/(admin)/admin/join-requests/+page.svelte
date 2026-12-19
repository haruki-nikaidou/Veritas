<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconUserQuestion } from '@tabler/icons-svelte';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import Pager from '#lib/components/pager.svelte';
	import WindowFields from '#lib/components/window-fields.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import {
		approveJoinRequest,
		joinRequestGroup,
		joinRequests,
		rejectJoinRequest
	} from '#lib/join-requests.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const groupId = $derived(page.url.searchParams.get('group') || null);
	const group = $derived(await joinRequestGroup(groupId));
</script>

<div class="flex flex-col gap-6">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">
			{group === null ? m.admin_join_requests() : m.join_requests_of({ group: group.name })}
		</h1>
		{#if group !== null}
			<Button href={resolve('/(admin)/admin/join-requests')} variant="link" size="sm" class="self-start px-0">
				{m.join_requests_all()}
			</Button>
		{/if}
	</div>

	<Deferred value={joinRequests({ groupId, pageToken: page.url.searchParams.get('page') ?? '' })}>
		{#snippet children({ groups, nextPage })}
			{#if groups.every((listed) => listed.requests.length === 0)}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconUserQuestion /></Empty.Media>
						<Empty.Title>{m.join_requests_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				{#each groups as listed (listed.id)}
					<section class="flex flex-col gap-3">
						{#if group === null}
							<h2 class="text-xl font-semibold">
								<a
									href={resolve('/(admin)/admin/groups/[id]', { id: listed.id })}
									class="underline-offset-4 hover:underline"
								>
									{listed.name}
								</a>
							</h2>
						{/if}
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.members_name()}</Table.Head>
									<Table.Head>{m.join_request_requested_at()}</Table.Head>
									<Table.Head>{m.join_request_expires_at()}</Table.Head>
									<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each listed.requests as request (request.memberId)}
									{@const key = `${listed.id}:${request.memberId}`}
									{@const approve = approveJoinRequest.for(key)}
									{@const reject = rejectJoinRequest.for(key)}
									<Table.Row>
										<Table.Cell>
											<a
												href={resolve('/(admin)/admin/members/[id]', { id: request.memberId })}
												class="font-medium underline-offset-4 hover:underline"
											>
												{request.name}
											</a>
										</Table.Cell>
										<Table.Cell class="text-muted-foreground">
											{request.createdAt ? formatDate(request.createdAt) : ''}
										</Table.Cell>
										<Table.Cell class="text-muted-foreground">
											{request.expiresAt ? formatDate(request.expiresAt) : ''}
										</Table.Cell>
										<Table.Cell>
											<div class="flex justify-end gap-2">
												<FormDialog
													form={approve}
													label={m.join_request_approve()}
													title={m.join_request_approve_title({ name: request.name, group: listed.name })}
													description={m.join_request_approve_description()}
													submit={m.join_request_approve()}
													success={(result) => m.join_request_approved({ name: result.approved })}
													variant="default"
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
												>
													<input {...reject.fields.group_id.as('hidden', listed.id)} />
													<input {...reject.fields.member_id.as('hidden', request.memberId)} />
												</ConfirmForm>
											</div>
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
						{#if listed.more}
							<Button
								href={`${resolve('/(admin)/admin/join-requests')}?group=${listed.id}`}
								variant="link"
								size="sm"
								class="self-start px-0"
							>
								{m.join_requests_more()}
							</Button>
						{/if}
					</section>
				{/each}
			{/if}
			<Pager next={nextPage} />
		{/snippet}
	</Deferred>
</div>
