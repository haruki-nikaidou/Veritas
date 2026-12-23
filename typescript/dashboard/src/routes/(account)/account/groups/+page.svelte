<script lang="ts">
	import { page } from '$app/state';
	import {
		Button,
		ContainedList,
		ContainedListItem,
		EmptyState,
		Heading,
		Link,
		Section,
		Stack,
		Tag,
		Text
	} from 'carbon-components-svelte';
	import type { TagProps } from 'carbon-components-svelte/src/Tag/Tag.svelte';
	import Group from 'carbon-icons-svelte/lib/Group.svelte';
	import ListChecked from 'carbon-icons-svelte/lib/ListChecked.svelte';
	import Password from 'carbon-icons-svelte/lib/Password.svelte';
	import UserFollow from 'carbon-icons-svelte/lib/UserFollow.svelte';
	import { joining, myMemberships, myRoles, requestToJoin } from '#lib/account-groups.remote.js';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import WindowText from '#lib/components/window-text.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';

	toastForm(
		() => requestToJoin,
		(result) => (result.requested ? m.groups_requested({ group: result.requested }) : null)
	);

	/** The joinable groups and the member's requests, shown by two sections. */
	const joiningPage = $derived(joining(page.url.searchParams.get('page') ?? ''));

	const STATE_LABELS = {
		pending: m.join_request_state_pending,
		approved: m.join_request_state_approved,
		rejected: m.join_request_state_rejected,
		expired: m.join_request_state_expired
	};
	const STATE_TAGS: Record<keyof typeof STATE_LABELS, TagProps['type']> = {
		pending: 'blue',
		approved: 'green',
		rejected: 'red',
		expired: 'outline'
	};
</script>

<PageTitle parts={[m.groups_title()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.groups_title()}</Heading>

	<Section level={2}>
		<Stack gap={5}>
			<Heading type="heading-03">{m.groups_your_groups()}</Heading>
			<Deferred value={myMemberships()} rows={2}>
				{#snippet children(memberships)}
					{#if memberships.length === 0}
						<EmptyState size="sm" titleText={m.groups_no_memberships()}>
							<svelte:fragment slot="illustration"><Group size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ContainedList>
							{#each memberships as membership (membership.groupId)}
								<ContainedListItem icon={Group}>
									<Stack gap={2}>
										<span class="title">{membership.groupName}</span>
										<WindowText window={membership.window} />
									</Stack>
								</ContainedListItem>
							{/each}
						</ContainedList>
					{/if}
				{/snippet}
			</Deferred>
		</Stack>
	</Section>

	<Section level={2}>
		<Stack gap={5}>
			<Heading type="heading-03">{m.groups_your_roles()}</Heading>
			<Deferred value={myRoles()} rows={2}>
				{#snippet children(roles)}
					{#if roles.length === 0}
						<EmptyState size="sm" titleText={m.groups_no_roles()}>
							<svelte:fragment slot="illustration"><Password size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ContainedList>
							{#each roles as role (role.id)}
								<ContainedListItem icon={Password}>
									<Stack gap={2}>
										<span class="title">{role.roleName}</span>
										<Text type="body-compact-01" color="secondary">
											{#if role.where.kind === 'organization'}
												{m.groups_role_organization()}
											{:else if role.where.kind === 'through'}
												{m.groups_role_through({ group: role.where.group })}
											{:else}
												{m.groups_role_in({ group: role.where.group })}
											{/if}
										</Text>
										<WindowText window={role.window} />
									</Stack>
								</ContainedListItem>
							{/each}
						</ContainedList>
					{/if}
				{/snippet}
			</Deferred>
		</Stack>
	</Section>

	<Section level={2}>
		<Stack gap={5}>
			<Heading type="heading-03">{m.groups_joinable()}</Heading>
			<Deferred value={joiningPage} rows={3}>
				{#snippet children({ groups, nextPage, requests })}
					{@const pending = new Set(
						requests.filter((request) => request.state === 'pending').map((request) => request.groupId)
					)}
					<Stack gap={5}>
						{#if groups.length === 0}
							<EmptyState size="sm" titleText={m.groups_none()}>
								<svelte:fragment slot="illustration"><UserFollow size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							<ContainedList>
								{#each groups as group (group.id)}
									<ContainedListItem icon={Group}>
										<div class="item">
											<div class="info">
												<Stack gap={2}>
													<span class="title">{group.name}</span>
													{#if group.description}
														<Text type="body-compact-01" color="secondary">{group.description}</Text>
													{/if}
												</Stack>
											</div>
											<Button
												form="request-to-join"
												{...requestToJoin.fields.group_id.as('submit', group.id)}
												kind="tertiary"
												size="small"
												disabled={pending.has(group.id)}
											>
												{pending.has(group.id) ? m.groups_pending() : m.groups_request()}
											</Button>
										</div>
									</ContainedListItem>
								{/each}
							</ContainedList>
						{/if}
						{#if nextPage !== null}
							<div>
								<Link href={`?page=${encodeURIComponent(nextPage)}`}>{m.groups_next_page()}</Link>
							</div>
						{/if}
					</Stack>
				{/snippet}
			</Deferred>
			<form id="request-to-join" {...requestToJoin}></form>
		</Stack>
	</Section>

	<Section level={2}>
		<Stack gap={5}>
			<Heading type="heading-03">{m.groups_your_requests()}</Heading>
			<Deferred value={joiningPage} rows={2}>
				{#snippet children({ requests })}
					{#if requests.length === 0}
						<EmptyState size="sm" titleText={m.groups_no_requests()}>
							<svelte:fragment slot="illustration"><ListChecked size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ContainedList>
							{#each requests as request (request.id)}
								<ContainedListItem icon={ListChecked}>
									<div class="item">
										<div class="info">
											<Stack gap={2}>
												<span class="title">{request.groupName}</span>
												{#if request.createdAt !== null}
													<Text type="body-compact-01" color="secondary">{formatDate(request.createdAt)}</Text>
												{/if}
											</Stack>
										</div>
										<Tag size="sm" type={STATE_TAGS[request.state]}>{STATE_LABELS[request.state]()}</Tag>
									</div>
								</ContainedListItem>
							{/each}
						</ContainedList>
					{/if}
				{/snippet}
			</Deferred>
		</Stack>
	</Section>
</Stack>

<style>
	/* Carbon's item action slot fits one icon button: text buttons sit beside the text, below it when narrow. */
	.item {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-04);
	}

	.info {
		flex: 1 1 15rem;
		min-width: 0;
	}

	.title {
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-heading-compact-01-line-height);
		overflow-wrap: anywhere;
	}
</style>
