<script lang="ts">
	import { untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import {
		Breadcrumb,
		BreadcrumbItem,
		Button,
		CodeSnippet,
		DataTable,
		EmptyState,
		Heading,
		InlineNotification,
		Stack,
		TextArea,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Checkmark from 'carbon-icons-svelte/lib/Checkmark.svelte';
	import Password from 'carbon-icons-svelte/lib/Password.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import type { SamlFormValues } from '#lib/applications.js';
	import {
		applicationDetail,
		deleteApplication,
		importSamlMetadata,
		rotateClientSecret,
		updateApplication
	} from '#lib/applications.remote.js';
	import ApplicationFormFields, { fillSaml } from '#lib/components/application-form-fields.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import ForwardAuthEndpoints from '#lib/components/forward-auth-endpoints.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SamlIdpEndpoints from '#lib/components/saml-idp-endpoints.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, params }: PageProps = $props();

	const detail = $derived(await applicationDetail(params.id));
	const application = $derived(detail.application);
	const mayWrite = $derived(can(data.abilities, 'connection.applications.write'));

	// This application's own instances: a rotated secret (shown only once)
	// and imported metadata leave with the page.
	const save = $derived(updateApplication.for(application.id));
	const rotate = $derived(rotateClientSecret.for(application.id));
	const importer = $derived(importSamlMetadata.for(application.id));

	const rotated = $derived(rotate.result?.rotated ?? null);

	/** The SAML settings last read from SP metadata, until the form is saved; kept when an import is refused. */
	let imported = $state<SamlFormValues | null>(untrack(() => importer.result?.imported ?? null));

	toastForm(
		() => save,
		() => m.application_saved()
	);
</script>

<PageTitle parts={[application.name, m.admin_applications()]} />

<Stack gap={7}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/applications')}>{m.admin_applications()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props}>{application.name}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<div class="title-row">
		<Stack gap={3}>
			<Heading type="heading-04">{application.name}</Heading>
			{#if application.createdAt}
				<p class="secondary">{m.application_created_on({ date: formatDate(application.createdAt) })}</p>
			{/if}
		</Stack>
		<div class="actions">
			<Button href={resolve('/(admin)/admin/access/[id]', { id: application.id })} kind="tertiary" size="small">
				{m.application_access()}
			</Button>
			{#if mayWrite}
				<ConfirmForm
					form={deleteApplication.for(application.id)}
					label={m.application_delete()}
					title={m.application_delete_title({ application: application.name })}
					description={m.application_delete_description()}
				/>
			{/if}
		</div>
	</div>

	{#if rotated !== null}
		<InlineNotification
			kind="success"
			lowContrast
			hideCloseButton
			title={m.application_rotated()}
			subtitle={m.application_secret_once()}
		>
			<div class="copy-row">
				<div class="grow">
					<TextInput value={rotated.value} readonly labelText={m.application_client_secret()} hideLabel />
				</div>
				<CopyButton value={rotated.value} />
			</div>
		</InlineNotification>
	{/if}

	<Tile>
		<Stack gap={6}>
			<Stack gap={3}>
				<h2 class="section">{m.application_connect()}</h2>
				<p class="secondary">
					{application.protocol === 'proxy'
						? m.application_connect_proxy_description()
						: application.protocol === 'saml'
							? m.application_connect_saml_description()
							: m.application_connect_description()}
				</p>
			</Stack>
			{#if application.protocol === 'proxy'}
				<ForwardAuthEndpoints
					id="application"
					endpoint={detail.forwardAuthEndpoint}
					nginxEndpoint={detail.forwardAuthNginxEndpoint}
				/>
			{:else if application.protocol === 'saml'}
				<SamlIdpEndpoints
					id="application"
					entityId={detail.samlEntityId}
					metadataUrl={detail.samlMetadataUrl}
					ssoUrl={detail.samlSsoUrl}
					sloUrl={detail.samlSloUrl}
				/>
			{:else if detail.sample !== null}
				<div class="copy-field">
					<TextInput id="client-id" labelText={m.application_client_id()} value={application.clientId} readonly />
					<CopyButton value={application.clientId} />
				</div>
				<div class="copy-field">
					<TextInput id="discovery-url" labelText={m.application_discovery_url()} value={detail.discoveryUrl} readonly />
					<CopyButton value={detail.discoveryUrl} />
				</div>
				<Stack gap={3}>
					<span class="label">{m.application_sample()}</span>
					<CodeSnippet
						type="multi"
						code={detail.sample}
						codeLabel={m.application_sample()}
						copyLabel={m.copy()}
						feedback={m.copy_done()}
						feedbackIcon={Checkmark}
						showMoreLess={false}
						maxCollapsedNumberOfRows={0}
					/>
				</Stack>
			{/if}
		</Stack>
	</Tile>

	{#if application.confidential}
		<Tile>
			<Stack gap={6}>
				<div class="title-row">
					<Stack gap={3}>
						<h2 class="section">{m.application_secrets()}</h2>
						<p class="secondary">{m.application_secrets_description()}</p>
					</Stack>
					{#if mayWrite}
						<FormDialog
							form={rotate}
							label={m.application_rotate()}
							title={m.application_rotate_title({ application: application.name })}
							description={m.application_rotate_description()}
							submit={m.application_rotate()}
						>
							<FormSelect
								id="overlap-secs"
								name={rotate.fields.overlap_secs.as('text').name}
								labelText={m.application_overlap()}
								value="86400"
								items={[
									{ value: '0', label: m.application_overlap_none() },
									{ value: '3600', label: m.application_overlap_hour() },
									{ value: '86400', label: m.application_overlap_day() },
									{ value: '604800', label: m.application_overlap_week() }
								]}
							/>
						</FormDialog>
					{/if}
				</div>
				{#if application.secrets.length === 0}
					<EmptyState size="sm" titleText={m.application_secrets_none()}>
						<svelte:fragment slot="illustration"><Password size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable
						size="short"
						headers={[
							{ key: 'createdAt', value: m.created_at() },
							{ key: 'expiresAt', value: m.application_secret_expires() }
						]}
						rows={application.secrets}
					>
						<svelte:fragment slot="cell" let:row let:cell>
							{#if cell.key === 'createdAt'}
								{row.createdAt ? formatDate(row.createdAt) : ''}
							{:else if cell.key === 'expiresAt'}
								<span class="secondary">
									{row.expiresAt ? formatDate(row.expiresAt) : m.application_secret_no_expiry()}
								</span>
							{/if}
						</svelte:fragment>
					</DataTable>
				{/if}
			</Stack>
		</Tile>
	{/if}

	<Tile>
		<Stack gap={6}>
			<div class="title-row">
				<h2 class="section">{m.application_settings()}</h2>
				{#if application.protocol === 'saml' && mayWrite}
					<FormDialog
						form={importer}
						onsuccess={(result) => {
							imported = result.imported;
							fillSaml(save.fields, result.imported);
						}}
						label={m.application_saml_import()}
						title={m.application_saml_import()}
						description={m.application_saml_import_description()}
						submit={m.application_saml_import_submit()}
					>
						<div class="metadata">
							<TextArea
								id="saml-metadata"
								labelText={m.application_saml_metadata_xml()}
								{...importer.fields.metadata.as('text')}
								rows={12}
								required
							/>
						</div>
					</FormDialog>
				{/if}
			</div>
			<form
				{...save.enhance(async ({ submit }) => {
					// What was saved replaces what was imported; the fields keep showing it.
					if (await submit()) imported = null;
				})}
			>
				<Stack gap={6}>
					<ApplicationFormFields fields={save.fields} application={application.values} disabled={!mayWrite} {imported} />
					{#if mayWrite}
						<div><Button type="submit">{m.save()}</Button></div>
					{/if}
				</Stack>
			</form>
		</Stack>
	</Tile>
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.title-row :global(h1) {
		overflow-wrap: anywhere;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}

	.section {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	.label {
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		letter-spacing: var(--cds-label-01-letter-spacing);
		line-height: var(--cds-label-01-line-height);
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

	/* The copy button sits beside the field, level with it below the label. */
	.copy-field {
		display: flex;
		align-items: flex-start;
		gap: var(--cds-spacing-03);
	}

	.copy-field > :global(.bx--form-item) {
		flex: 1;
		min-width: 0;
	}

	.copy-field > :global(.bx--copy-btn) {
		flex: none;
		margin-block-start: var(--cds-spacing-06);
	}

	.metadata :global(textarea) {
		max-height: 18rem;
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}
</style>
