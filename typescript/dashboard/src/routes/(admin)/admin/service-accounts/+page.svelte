<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconRobot, IconSearch } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import Pager from '#lib/components/pager.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { createServiceAccount, serviceAccountList } from '#lib/service-accounts.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const search = $derived(page.url.searchParams.get('q') ?? '');
	const state = $derived(page.url.searchParams.get('state') ?? '');
</script>

<div class="flex flex-col gap-6">
	<div class="flex items-center gap-3">
		<h1 class="text-2xl font-semibold">{m.admin_service_accounts()}</h1>
		{#if can(data.abilities, 'membership.service_accounts.write')}
			<div class="ms-auto">
				<FormDialog
					form={createServiceAccount}
					label={m.service_accounts_create()}
					title={m.service_accounts_create()}
					description={m.service_accounts_create_description()}
					submit={m.service_accounts_create()}
					variant="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-username">{m.members_username()}</Field.FieldLabel>
						<Input
							id="create-username"
							{...createServiceAccount.fields.username.as('text')}
							autocomplete="off"
							autocapitalize="none"
							spellcheck="false"
							required
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="create-display-name">{m.member_display_name()}</Field.FieldLabel>
						<Input
							id="create-display-name"
							{...createServiceAccount.fields.display_name.as('text')}
							autocomplete="off"
							required
						/>
					</Field.Field>
				</FormDialog>
			</div>
		{/if}
	</div>

	<form method="GET" class="flex flex-wrap items-end gap-3">
		<Field.Field class="w-64">
			<Field.FieldLabel for="q">{m.members_search()}</Field.FieldLabel>
			<Input id="q" name="q" type="search" value={search} placeholder={m.members_search_hint()} />
		</Field.Field>
		<Field.Field class="w-48">
			<Field.FieldLabel for="state">{m.members_state()}</Field.FieldLabel>
			<FormSelect
				id="state"
				name="state"
				value={state}
				class="w-full"
				items={[
					{ value: '', label: m.members_state_any() },
					{ value: 'active', label: m.member_state_active() },
					{ value: 'suspended', label: m.member_state_suspended() },
					{ value: 'deleted', label: m.member_state_deleted() }
				]}
			/>
		</Field.Field>
		<Button type="submit" variant="outline">
			<IconSearch data-icon="inline-start" />
			{m.members_search_submit()}
		</Button>
	</form>

	<Deferred
		value={serviceAccountList({ query: search, state, pageToken: page.url.searchParams.get('page') ?? '' })}
	>
		{#snippet children({ accounts, nextPage })}
			{#if accounts.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconRobot /></Empty.Media>
						<Empty.Title>{m.service_accounts_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.members_name()}</Table.Head>
							<Table.Head>{m.members_username()}</Table.Head>
							<Table.Head>{m.members_state()}</Table.Head>
							<Table.Head>{m.created_at()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each accounts as account (account.id)}
							<Table.Row>
								<Table.Cell>
									<a
										href={resolve('/(admin)/admin/service-accounts/[id]', { id: account.id })}
										class="font-medium underline-offset-4 hover:underline"
									>
										{account.name}
									</a>
								</Table.Cell>
								<Table.Cell class="text-muted-foreground">{account.username}</Table.Cell>
								<Table.Cell><MemberStateBadge state={account.state} /></Table.Cell>
								<Table.Cell class="text-muted-foreground">
									{account.createdAt ? formatDate(account.createdAt) : ''}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
			<Pager next={nextPage} />
		{/snippet}
	</Deferred>
</div>
