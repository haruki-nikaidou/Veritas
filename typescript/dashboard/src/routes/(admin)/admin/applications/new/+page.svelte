<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		Breadcrumb,
		BreadcrumbItem,
		Button,
		CodeSnippet,
		Heading,
		InlineNotification,
		Stack,
		TextArea,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Checkmark from 'carbon-icons-svelte/lib/Checkmark.svelte';
	import type { SamlFormValues } from '#lib/applications.js';
	import { createApplication, importSamlMetadata } from '#lib/applications.remote.js';
	import ApplicationFormFields, { fillSaml } from '#lib/components/application-form-fields.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import ForwardAuthEndpoints from '#lib/components/forward-auth-endpoints.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SamlIdpEndpoints from '#lib/components/saml-idp-endpoints.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	// This page's own instances: what was created (its secret is shown only
	// once) and what was imported leave with the page.
	const create = createApplication.for('new');
	const importer = importSamlMetadata.for('new');

	const created = $derived(create.result?.created ?? null);
	/** The SAML settings last read from SP metadata; kept when an import is refused. */
	let imported = $state<SamlFormValues | null>(importer.result?.imported ?? null);

	// What was created stays on the page: its secret is shown only once.
	toastForm(
		() => create,
		() => null
	);
</script>

<PageTitle parts={[m.applications_new(), m.admin_applications()]} />

{#snippet copyField(id: string, label: string, value: string, hint?: string)}
	<div class="copy-field">
		<TextInput {id} labelText={label} helperText={hint ?? ''} {value} readonly />
		<CopyButton {value} />
	</div>
{/snippet}

<Stack gap={7}>
	<Breadcrumb noTrailingSlash>
		<BreadcrumbItem href={resolve('/(admin)/admin/applications')}>{m.admin_applications()}</BreadcrumbItem>
		<BreadcrumbItem isCurrentPage let:props>
			<span {...props}>{m.applications_new()}</span>
		</BreadcrumbItem>
	</Breadcrumb>

	<div class="title-row">
		<Heading type="heading-04">{m.applications_new()}</Heading>
		{#if created === null}
			<FormDialog
				form={importer}
				onsuccess={(result) => {
					imported = result.imported;
					fillSaml(create.fields, result.imported);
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

	{#if created !== null}
		<Tile>
			<Stack gap={6}>
				<Stack gap={3}>
					<h2 class="section">{m.application_created()}</h2>
					<p class="secondary">
						{created.protocol === 'proxy'
							? m.application_created_proxy_description()
							: created.protocol === 'saml'
								? m.application_created_saml_description()
								: m.application_created_description()}
					</p>
				</Stack>
				{#if created.protocol === 'proxy'}
					<Stack gap={3}>
						<span class="label">{m.application_hosts()}</span>
						<ul class="hosts">
							{#each created.hosts as host (host)}
								<li><code>{host}</code></li>
							{/each}
						</ul>
					</Stack>
					<ForwardAuthEndpoints
						id="created"
						endpoint={created.forwardAuthEndpoint}
						nginxEndpoint={created.forwardAuthNginxEndpoint}
					/>
				{:else if created.protocol === 'saml'}
					<TextInput
						id="created-entity-id"
						labelText={m.application_saml_entity_id()}
						value={created.entityId}
						readonly
					/>
					<SamlIdpEndpoints
						id="created"
						entityId={created.idpEntityId}
						metadataUrl={created.idpMetadataUrl}
						ssoUrl={created.idpSsoUrl}
						sloUrl={created.idpSloUrl}
					/>
				{:else}
					{@render copyField('created-client-id', m.application_client_id(), created.clientId)}
					{#if created.clientSecret !== null}
						{@render copyField(
							'created-client-secret',
							m.application_client_secret(),
							created.clientSecret,
							m.application_secret_once()
						)}
					{/if}
					{@render copyField('created-discovery-url', m.application_discovery_url(), created.discoveryUrl)}
					<Stack gap={3}>
						<span class="label">{m.application_sample()}</span>
						<CodeSnippet
							type="multi"
							code={created.sample}
							codeLabel={m.application_sample()}
							copyLabel={m.copy()}
							feedback={m.copy_done()}
							feedbackIcon={Checkmark}
							showMoreLess={false}
							maxCollapsedNumberOfRows={0}
						/>
					</Stack>
				{/if}
				<InlineNotification
					kind="info"
					lowContrast
					hideCloseButton
					subtitle={m.application_created_access()}
				/>
				<div class="actions">
					<Button href={resolve('/(admin)/admin/applications/[id]', { id: created.id })}>
						{m.application_open()}
					</Button>
					<Button href={resolve('/(admin)/admin/access/[id]', { id: created.id })} kind="tertiary">
						{m.application_access()}
					</Button>
				</div>
			</Stack>
		</Tile>
	{:else}
		<form {...create.enhance(keepValues)}>
			<Stack gap={6}>
				<ApplicationFormFields fields={create.fields} {imported} />
				<div><Button type="submit">{m.applications_create()}</Button></div>
			</Stack>
		</form>
	{/if}
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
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

	.hosts {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	code {
		font-family: var(--cds-code-02-font-family);
		font-size: var(--cds-code-02-font-size);
		overflow-wrap: anywhere;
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
