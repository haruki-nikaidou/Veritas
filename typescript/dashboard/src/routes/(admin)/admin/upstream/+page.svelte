<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import {
		Checkbox,
		DataTable,
		EmptyState,
		Heading,
		InlineNotification,
		PasswordInput,
		Stack,
		Tag,
		TextInput,
		Toggle
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Login from 'carbon-icons-svelte/lib/Login.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		createUpstreamProvider,
		deleteUpstreamProvider,
		updateUpstreamProvider,
		upstreamProviders,
		upstreamRedirectUri
	} from '#lib/upstream.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const redirectUri = $derived(await upstreamRedirectUri());
	const mayWrite = $derived(can(data.abilities, 'auth.upstream_providers.write'));

	/** The fields a provider's forms share. */
	interface ProviderFields {
		display_name: RemoteFormField<string>;
		client_id: RemoteFormField<string>;
		_client_secret: RemoteFormField<string>;
		link_by_verified_email: RemoteFormField<boolean>;
		enabled: RemoteFormField<boolean>;
	}

	function kindLabel(kind: Awaited<ReturnType<typeof upstreamProviders>>[number]['kind']): string {
		switch (kind) {
			case 'oidc':
				return m.upstream_kind_oidc();
			case 'google':
				return 'Google';
			case 'github':
				return 'GitHub';
			case 'discord':
				return 'Discord';
			case null:
				return m.upstream_kind_unknown();
		}
	}
</script>

<PageTitle parts={[m.admin_upstream(), m.nav_admin()]} />

{#snippet commonFields(
	id: string,
	fields: ProviderFields,
	provider?: { displayName: string; clientId: string; linkByVerifiedEmail: boolean; enabled: boolean }
)}
	<TextInput
		id="{id}-display-name"
		labelText={m.upstream_display_name()}
		helperText={m.upstream_display_name_hint()}
		{...fields.display_name.as('text', provider?.displayName ?? '')}
		required
	/>
	<TextInput
		id="{id}-client-id"
		labelText={m.upstream_client_id()}
		{...fields.client_id.as('text', provider?.clientId ?? '')}
		autocomplete="off"
		required
	/>
	<PasswordInput
		id="{id}-client-secret"
		labelText={m.upstream_client_secret()}
		helperText={provider !== undefined ? m.upstream_client_secret_keep() : ''}
		hidePasswordLabel={m.password_hide()}
		showPasswordLabel={m.password_show()}
		{...fields._client_secret.as('password')}
		autocomplete="off"
		required={provider === undefined}
	/>
	<Checkbox
		id="{id}-link-by-email"
		name={fields.link_by_verified_email.as('checkbox').name}
		labelText={m.upstream_link_by_email()}
		helperText={m.upstream_link_by_email_hint()}
		checked={provider?.linkByVerifiedEmail ?? false}
	/>
	<!-- No on/off text beside the switch: the label and hint say what it does. -->
	<Toggle
		id="{id}-enabled"
		name={fields.enabled.as('checkbox').name}
		labelText={m.upstream_enabled()}
		helperText={m.upstream_enabled_hint()}
		labelA=""
		labelB=""
		toggled={provider?.enabled ?? true}
	/>
{/snippet}

<Stack gap={7}>
	<div class="title-row">
		<Stack gap={3}>
			<Heading type="heading-04">{m.admin_upstream()}</Heading>
			<p class="secondary">{m.upstream_description()}</p>
		</Stack>
		{#if mayWrite}
			<FormDialog
				form={createUpstreamProvider}
				success={() => m.upstream_created()}
				label={m.upstream_create()}
				title={m.upstream_create()}
				submit={m.upstream_create_submit()}
				kind="primary"
				size="default"
				icon={Add}
			>
				<FormSelect
					id="create-kind"
					name={createUpstreamProvider.fields.kind.as('text').name}
					labelText={m.upstream_kind()}
					value="oidc"
					items={[
						{ value: 'oidc', label: m.upstream_kind_oidc() },
						{ value: 'google', label: 'Google' },
						{ value: 'github', label: 'GitHub' },
						{ value: 'discord', label: 'Discord' }
					]}
				/>
				<TextInput
					id="create-issuer"
					labelText={m.upstream_issuer()}
					helperText={m.upstream_issuer_hint()}
					{...createUpstreamProvider.fields.issuer.as('url')}
					placeholder="https://"
				/>
				{@render commonFields('create', createUpstreamProvider.fields)}
			</FormDialog>
		{/if}
	</div>

	{#if redirectUri !== null}
		<InlineNotification
			kind="info"
			lowContrast
			hideCloseButton
			title={m.upstream_redirect_uri()}
			subtitle={m.upstream_redirect_uri_hint()}
		>
			<div class="copy-row">
				<div class="grow">
					<TextInput value={redirectUri} readonly labelText={m.upstream_redirect_uri()} hideLabel />
				</div>
				<CopyButton value={redirectUri} />
			</div>
		</InlineNotification>
	{/if}

	<Deferred value={upstreamProviders()}>
		{#snippet children(providers)}
			{#if providers.length === 0}
				<EmptyState size="sm" titleText={m.upstream_none()}>
					<svelte:fragment slot="illustration"><Login size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					headers={[
						{ key: 'displayName', value: m.upstream_display_name() },
						{ key: 'kind', value: m.upstream_kind() },
						{ key: 'clientId', value: m.upstream_client_id() },
						{ key: 'state', value: m.upstream_state(), sort: false },
						{ key: 'createdAt', value: m.created_at() },
						...(mayWrite ? [{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' } as const] : [])
					]}
					rows={providers}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'displayName'}
							<strong class="name">{row.displayName}</strong>
						{:else if cell.key === 'kind'}
							<span class="kind">
								<span>{kindLabel(row.kind)}</span>
								{#if row.issuer !== null}
									<span class="secondary small">{row.issuer}</span>
								{/if}
							</span>
						{:else if cell.key === 'clientId'}
							<code>{row.clientId}</code>
						{:else if cell.key === 'state'}
							{#if row.enabled}
								<Tag size="sm" type="green">{m.upstream_state_enabled()}</Tag>
							{:else}
								<Tag size="sm" type="outline">{m.upstream_state_disabled()}</Tag>
							{/if}
							{#if row.linkByVerifiedEmail}
								<Tag size="sm" type="outline">{m.upstream_links_by_email()}</Tag>
							{/if}
						{:else if cell.key === 'createdAt'}
							<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{:else if cell.key === 'actions'}
							{@const update = updateUpstreamProvider.for(row.id)}
							<div class="actions">
								<FormDialog
									form={update}
									label={m.upstream_edit()}
									title={m.upstream_edit_title({ provider: row.displayName })}
									submit={m.save()}
									success={() => m.upstream_updated()}
								>
									{@render commonFields(`edit-${row.id}`, update.fields, row)}
								</FormDialog>
								<ConfirmForm
									form={deleteUpstreamProvider.for(row.id)}
									label={m.upstream_delete()}
									title={m.upstream_delete_title({ provider: row.displayName })}
									description={m.upstream_delete_description()}
									success={() => m.upstream_deleted()}
								/>
							</div>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
		{/snippet}
	</Deferred>
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	.small {
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
		overflow-wrap: anywhere;
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.kind {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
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
