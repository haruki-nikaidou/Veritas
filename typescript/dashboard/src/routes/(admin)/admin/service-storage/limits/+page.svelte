<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { Button, DataTable, EmptyState, ProgressBar, Stack, Tag, Text, TextInput } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import DataBase from 'carbon-icons-svelte/lib/DataBase.svelte';
	import { bytesToGibInput, formatBytes, percentUsed } from '#lib/bytes.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import {
		clearMemberLimit,
		defaultLimit,
		memberUsage,
		setDefaultLimit,
		setLimitByUsername,
		setMemberLimit
	} from '#lib/storage.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	type Member = Awaited<ReturnType<typeof memberUsage>>[number] & { id: string };

	const defaultLimitBytes = $derived(await defaultLimit());

	toastForm(() => setDefaultLimit, () => m.storage_limits_default_saved());

	const headers: DataTableHeader<Member>[] = $derived([
		{ key: 'name', value: m.storage_limits_member() },
		{ key: 'limitBytes', value: m.storage_limits_limit() },
		{ key: 'usedBytes', value: m.storage_limits_used() },
		{ key: 'progress', empty: true, value: m.storage_limits_used(), width: '10rem' },
		{ key: 'actions', empty: true, value: m.actions() }
	]);
</script>

<PageTitle parts={[m.storage_nav_limits(), m.admin_service_storage()]} />

{#snippet limitField(id: string, field: RemoteFormField<string>, value: string)}
	<TextInput
		{id}
		{...field.as('text', value)}
		labelText={m.storage_limits_limit()}
		helperText={m.storage_limits_limit_hint()}
		inputmode="decimal"
		pattern={'\\d+(\\.\\d{1,3})?'}
		required
	/>
{/snippet}

<Stack gap={9}>
	<Stack gap={2}>
		<Text tag="h2" type="heading-03">{m.storage_nav_limits()}</Text>
		<Text color="secondary">{m.storage_limits_page_description()}</Text>
	</Stack>

	<Stack tag="section" gap={5}>
		<Text tag="h3" type="heading-02">{m.storage_limits_default()}</Text>
		<form {...setDefaultLimit.enhance(keepValues)} class="inline-form">
			<div class="amount">
				<TextInput
					id="default-limit"
					{...setDefaultLimit.fields.limit.as('text', bytesToGibInput(BigInt(defaultLimitBytes)))}
					labelText={m.storage_limits_limit()}
					inputmode="decimal"
					pattern={'\\d+(\\.\\d{1,3})?'}
					required
				/>
			</div>
			<Button type="submit" size="field">{m.save()}</Button>
		</form>
		<Text type="helper-text-01" color="helper">{m.storage_limits_default_hint()}</Text>
	</Stack>

	<Stack tag="section" gap={5}>
		<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="center" gap={5}>
			<Text tag="h3" type="heading-02">{m.storage_limits_members()}</Text>
			<FormDialog
				form={setLimitByUsername}
				label={m.storage_limits_set_for()}
				title={m.storage_limits_set_for()}
				submit={m.save()}
				success={() => m.storage_limits_limit_set()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<UsernameField id="set-limit-for-username" field={setLimitByUsername.fields.username} />
				{@render limitField('set-limit-for-limit', setLimitByUsername.fields.limit, '')}
			</FormDialog>
		</Stack>

		<Deferred value={memberUsage()}>
			{#snippet children(members)}
				{#if members.length === 0}
					<EmptyState size="sm" titleText={m.storage_limits_none()}>
						<svelte:fragment slot="illustration"><DataBase size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable
						{headers}
						rows={members.map((member) => ({ ...member, id: member.memberId }))}
						size="short"
					>
						<svelte:fragment slot="cell" let:row let:cell>
							{#if cell.key === 'name'}
								<span class="member">
									<span class="name">{row.name}</span>
									{#if row.username !== null && row.username !== row.name}
										<span class="username">@{row.username}</span>
									{/if}
								</span>
							{:else if cell.key === 'limitBytes'}
								<Stack orientation="horizontal" wrap="wrap" align="center" gap={3}>
									<span class="num">{formatBytes(BigInt(row.limitBytes))}</span>
									{#if row.limitOverridden}
										<Tag size="sm" type="outline">{m.storage_limits_own()}</Tag>
									{/if}
								</Stack>
							{:else if cell.key === 'usedBytes'}
								<span class="num">{formatBytes(BigInt(row.usedBytes))}</span>
							{:else if cell.key === 'progress'}
								<ProgressBar
									value={percentUsed(row.usedBytes, row.limitBytes)}
									max={100}
									size="sm"
									labelText={m.storage_limits_used()}
									hideLabel
								/>
							{:else if cell.key === 'actions'}
								{@const setLimit = setMemberLimit.for(row.memberId)}
								<Stack orientation="horizontal" justify="end" gap={3}>
									<FormDialog
										form={setLimit}
										label={m.storage_limits_set()}
										title={m.storage_limits_set_title({ member: row.name })}
										submit={m.save()}
										success={() => m.storage_limits_limit_set()}
										kind="ghost"
									>
										{@render limitField(
											`set-limit-${row.memberId}`,
											setLimit.fields.limit,
											bytesToGibInput(BigInt(row.limitBytes))
										)}
									</FormDialog>
									{#if row.limitOverridden}
										<ConfirmForm
											form={clearMemberLimit.for(row.memberId)}
											label={m.storage_limits_clear()}
											title={m.storage_limits_clear_title({ member: row.name })}
											description={m.storage_limits_clear_description()}
											success={() => m.storage_limits_cleared()}
											kind="danger-ghost"
										/>
									{/if}
								</Stack>
							{/if}
						</svelte:fragment>
					</DataTable>
				{/if}
			{/snippet}
		</Deferred>
	</Stack>
</Stack>

<style>
	/* The limit and its save button on one line, the button level with the field. */
	.inline-form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-05);
	}

	.amount {
		width: 12rem;
	}

	.member {
		display: flex;
		flex-direction: column;
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.username {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.num {
		font-variant-numeric: tabular-nums;
	}
</style>
