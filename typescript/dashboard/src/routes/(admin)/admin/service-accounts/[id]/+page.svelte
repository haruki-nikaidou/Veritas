<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		Breadcrumb,
		BreadcrumbItem,
		DataTable,
		EmptyState,
		FormHelperText,
		Heading,
		InlineNotification,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Password from 'carbon-icons-svelte/lib/Password.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		changeServiceAccountUsername,
		createServiceAccountSecret,
		deleteServiceAccount,
		reinstateServiceAccount,
		renameServiceAccount,
		restoreServiceAccount,
		revokeServiceAccountSecret,
		rotateServiceAccountSecret,
		serviceAccount,
		serviceAccountSecrets,
		suspendServiceAccount
	} from '#lib/service-accounts.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const account = $derived(await serviceAccount(page.params.id ?? ''));
	const mayWrite = $derived(can(data.abilities, 'membership.service_accounts.write'));
	const mayWriteSecrets = $derived(
		can(data.abilities, 'auth.service_account_secrets.write') && account.state !== 'deleted'
	);
	// A new secret stays on the page: it is shown only once.
	let issued = $state<{ name: string; value: string } | null>(null);

	/** Show a new secret instead of toasting it. */
	function show(result: { issued: { name: string; value: string } }): null {
		issued = result.issued;
		return null;
	}
</script>

<PageTitle parts={[account.name, m.admin_service_accounts()]} />

{#snippet expiry(id: string, field: RemoteFormField<string>)}
	<Stack gap={3}>
		<DateTimePicker {id} name={field.as('text').name} labelText={m.service_account_secret_expires()} />
		<FormHelperText>{m.service_account_secret_expiry_hint()}</FormHelperText>
	</Stack>
{/snippet}

<Stack gap={7}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/service-accounts')}>{m.admin_service_accounts()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props}>{account.name}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<div class="title">
		<div class="heading">
			<Heading type="heading-04">{account.name}</Heading>
			<MemberStateBadge state={account.state} />
		</div>
		{#if mayWrite}
			<div class="actions">
				{#if account.state !== 'deleted'}
					{@const rename = renameServiceAccount.for(account.id)}
					{@const changeUsername = changeServiceAccountUsername.for(account.id)}
					<FormDialog
						form={rename}
						label={m.service_account_rename()}
						title={m.service_account_rename_title({ name: account.name })}
						submit={m.save()}
						success={() => m.service_account_renamed()}
					>
						<TextInput
							id="rename-display-name"
							{...rename.fields.display_name.as('text', account.displayName)}
							labelText={m.member_display_name()}
							autocomplete="off"
							required
						/>
					</FormDialog>
					<FormDialog
						form={changeUsername}
						label={m.service_account_username()}
						title={m.service_account_username_title({ name: account.name })}
						submit={m.save()}
						success={() => m.service_account_username_changed()}
					>
						<TextInput
							id="change-username"
							{...changeUsername.fields.username.as('text', account.username)}
							labelText={m.members_username()}
							autocomplete="off"
							autocapitalize="none"
							spellcheck="false"
							required
						/>
					</FormDialog>
				{/if}
				{#if account.state === 'active'}
					<ConfirmForm
						form={suspendServiceAccount.for(account.id)}
						success={() => m.service_account_suspended()}
						label={m.service_account_suspend()}
						title={m.service_account_suspend_title({ name: account.name })}
						description={m.service_account_suspend_description()}
					/>
				{:else if account.state === 'suspended'}
					<ConfirmForm
						form={reinstateServiceAccount.for(account.id)}
						success={() => m.service_account_reinstated()}
						label={m.service_account_reinstate()}
						title={m.service_account_reinstate_title({ name: account.name })}
						description={m.service_account_reinstate_description()}
						kind="tertiary"
					/>
				{/if}
				{#if account.state === 'deleted'}
					<ConfirmForm
						form={restoreServiceAccount.for(account.id)}
						success={() => m.service_account_restored()}
						label={m.service_account_restore()}
						title={m.service_account_restore_title({ name: account.name })}
						description={m.service_account_restore_description()}
						kind="tertiary"
					/>
				{:else}
					<ConfirmForm
						form={deleteServiceAccount.for(account.id)}
						success={() => m.service_account_deleted()}
						label={m.service_account_delete()}
						title={m.service_account_delete_title({ name: account.name })}
						description={m.service_account_delete_description()}
					/>
				{/if}
			</div>
		{/if}
	</div>

	{#if issued !== null}
		<InlineNotification
			kind="success"
			lowContrast
			hideCloseButton
			title={m.service_account_secret_issued({ name: issued.name })}
			subtitle={m.service_account_secret_issued_once()}
		>
			<div class="copy-row">
				<div class="grow">
					<TextInput value={issued.value} readonly labelText={m.service_account_secret_value()} hideLabel />
				</div>
				<CopyButton value={issued.value} />
			</div>
		</InlineNotification>
	{/if}

	<Tile>
		<Stack gap={5}>
			<h2 class="section">{m.member_profile()}</h2>
			<StructuredList condensed flush>
				<StructuredListBody>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.members_username()}</StructuredListCell>
						<StructuredListCell>{account.username}</StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.member_display_name()}</StructuredListCell>
						<StructuredListCell>{account.displayName || '—'}</StructuredListCell>
					</StructuredListRow>
					<StructuredListRow>
						<StructuredListCell noWrap>{m.created_at()}</StructuredListCell>
						<StructuredListCell>{account.createdAt ? formatDate(account.createdAt) : '—'}</StructuredListCell>
					</StructuredListRow>
					{#if account.deletedAt}
						<StructuredListRow>
							<StructuredListCell noWrap>{m.member_deleted_at()}</StructuredListCell>
							<StructuredListCell>{formatDate(account.deletedAt)}</StructuredListCell>
						</StructuredListRow>
					{/if}
				</StructuredListBody>
			</StructuredList>
		</Stack>
	</Tile>

	<Deferred value={serviceAccountSecrets(account.id)} rows={3}>
		{#snippet children(secrets)}
			{#if secrets !== null}
				<section>
					<Stack gap={5}>
						<div class="title">
							<h2 class="section">{m.service_account_secrets()}</h2>
							{#if mayWriteSecrets}
								{@const create = createServiceAccountSecret.for(account.id)}
								<FormDialog
									form={create}
									success={show}
									label={m.service_account_secret_create()}
									title={m.service_account_secret_create()}
									description={m.service_account_secret_create_description()}
									submit={m.service_account_secret_create()}
									kind="primary"
									icon={Add}
								>
									<TextInput
										id="secret-name"
										{...create.fields.name.as('text')}
										labelText={m.service_account_secret_name()}
										autocomplete="off"
										required
									/>
									{@render expiry('secret-expires', create.fields.expires_at)}
								</FormDialog>
							{/if}
						</div>
						{#if secrets.length === 0}
							<EmptyState titleText={m.service_account_secrets_none()} size="sm">
								<svelte:fragment slot="illustration"><Password size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							<DataTable
								size="short"
								headers={[
									{ key: 'name', value: m.service_account_secret_name() },
									{ key: 'createdAt', value: m.created_at() },
									{ key: 'expiresAt', value: m.service_account_secret_expires() },
									{ key: 'lastUsedAt', value: m.service_account_secret_last_used() },
									...(mayWriteSecrets
										? [{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const]
										: [])
								]}
								rows={secrets}
							>
								<svelte:fragment slot="cell" let:row let:cell>
									{#if cell.key === 'name'}
										<strong class="name">{row.name}</strong>
									{:else if cell.key === 'createdAt'}
										<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
									{:else if cell.key === 'expiresAt'}
										<span class="secondary">
											{row.expiresAt ? formatDate(row.expiresAt) : m.service_account_secret_never()}
										</span>
									{:else if cell.key === 'lastUsedAt'}
										<span class="secondary">
											{row.lastUsedAt ? formatDate(row.lastUsedAt) : m.service_account_secret_unused()}
										</span>
									{:else if cell.key === 'actions'}
										{@const rotate = rotateServiceAccountSecret.for(row.id)}
										{@const revoke = revokeServiceAccountSecret.for(row.id)}
										<div class="actions end">
											<FormDialog
												form={rotate}
												success={show}
												label={m.service_account_secret_rotate()}
												title={m.service_account_secret_rotate_title({ name: row.name })}
												description={m.service_account_secret_rotate_description()}
												submit={m.service_account_secret_rotate()}
											>
												<input {...rotate.fields.service_account_id.as('hidden', account.id)} />
												<FormSelect
													id="overlap-{row.id}"
													name={rotate.fields.overlap.as('text').name}
													value="86400"
													labelText={m.service_account_secret_overlap()}
													items={[
														{ value: '0', label: m.service_account_overlap_none() },
														{ value: '3600', label: m.service_account_overlap_hour() },
														{ value: '86400', label: m.service_account_overlap_day() }
													]}
												/>
												{@render expiry(`rotate-expires-${row.id}`, rotate.fields.expires_at)}
											</FormDialog>
											<ConfirmForm
												form={revoke}
												label={m.service_account_secret_revoke()}
												title={m.service_account_secret_revoke_title({ name: row.name })}
												description={m.service_account_secret_revoke_description()}
												success={() => m.service_account_secret_revoked()}
											>
												<input {...revoke.fields.service_account_id.as('hidden', account.id)} />
											</ConfirmForm>
										</div>
									{/if}
								</svelte:fragment>
							</DataTable>
						{/if}
					</Stack>
				</section>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-04);
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}

	.end {
		justify-content: flex-end;
	}

	.section {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	.copy-row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		width: 100%;
		margin-block: var(--cds-spacing-03);
	}

	.grow {
		flex: 1;
		min-width: 0;
	}
</style>
