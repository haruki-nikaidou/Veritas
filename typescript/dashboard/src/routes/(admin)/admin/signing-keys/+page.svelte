<script lang="ts">
	import { DataTable, EmptyState, Heading, Stack, Tag } from 'carbon-components-svelte';
	import type { TagProps } from 'carbon-components-svelte/src/Tag/Tag.svelte';
	import Password from 'carbon-icons-svelte/lib/Password.svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import {
		activateSamlCertificate,
		cancelSamlCertificateRotation,
		rotateSigningKey,
		samlCertificates,
		signingKeys,
		startSamlCertificateRotation
	} from '#lib/signing-keys.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const mayWrite = $derived(can(data.abilities, 'connection.signing_keys.write'));

	const LABELS = {
		pending: m.signing_keys_state_pending,
		active: m.signing_keys_state_active,
		retiring: m.signing_keys_state_retiring,
		retired: m.signing_keys_state_retired
	};
	const TAG_TYPES: Record<keyof typeof LABELS, TagProps['type']> = {
		pending: 'blue',
		active: 'green',
		retiring: 'warm-gray',
		retired: 'outline'
	};
</script>

<PageTitle parts={[m.admin_signing_keys(), m.nav_admin()]} />

<Stack gap={7}>
	<div class="title-row">
		<Stack gap={3}>
			<Heading type="heading-04">{m.admin_signing_keys()}</Heading>
			<p class="secondary">{m.signing_keys_hint()}</p>
		</Stack>
		{#if mayWrite}
			<ConfirmForm
				form={rotateSigningKey}
				success={() => m.signing_keys_rotated()}
				label={m.signing_keys_rotate()}
				title={m.signing_keys_rotate_title()}
				description={m.signing_keys_rotate_description()}
				kind="primary"
				size="default"
			/>
		{/if}
	</div>

	<Deferred value={signingKeys()}>
		{#snippet children(keys)}
			{#if keys.length === 0}
				<EmptyState size="sm" titleText={m.signing_keys_none()}>
					<svelte:fragment slot="illustration"><Password size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<DataTable
					size="short"
					headers={[
						{ key: 'id', value: m.signing_keys_kid() },
						{ key: 'state', value: m.signing_keys_state() },
						{ key: 'createdAt', value: m.created_at() },
						{ key: 'activatedAt', value: m.signing_keys_activated() },
						{ key: 'retiredAt', value: m.signing_keys_retired() }
					]}
					rows={keys}
				>
					<svelte:fragment slot="cell" let:row let:cell>
						{#if cell.key === 'id'}
							<code>{row.id}</code>
						{:else if cell.key === 'state'}
							{#if row.state !== null}
								<Tag size="sm" type={TAG_TYPES[row.state]}>{LABELS[row.state]()}</Tag>
							{/if}
						{:else if cell.key === 'createdAt'}
							<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
						{:else if cell.key === 'activatedAt'}
							<span class="secondary">
								{#if row.activatedAt}
									{formatDate(row.activatedAt)}
								{:else if row.activatesAt}
									{m.signing_keys_scheduled({ date: formatDate(row.activatesAt) })}
								{/if}
							</span>
						{:else if cell.key === 'retiredAt'}
							<span class="secondary">
								{#if row.retiredAt}
									{formatDate(row.retiredAt)}
								{:else if row.retireAt}
									{m.signing_keys_scheduled({ date: formatDate(row.retireAt) })}
								{/if}
							</span>
						{/if}
					</svelte:fragment>
				</DataTable>
			{/if}
		{/snippet}
	</Deferred>

	<section>
		<Stack gap={5}>
			<Stack gap={3}>
				<h2 class="section">{m.saml_certificates_title()}</h2>
				<p class="secondary">{m.saml_certificates_hint()}</p>
			</Stack>
			<Deferred value={samlCertificates()}>
				{#snippet children(certificates)}
					<Stack gap={5}>
						{#if mayWrite && !certificates.some((certificate) => certificate.state === 'pending')}
							<div>
								<ConfirmForm
									form={startSamlCertificateRotation}
									success={() => m.saml_certificates_started()}
									label={m.saml_certificates_start()}
									title={m.saml_certificates_start_title()}
									description={m.saml_certificates_start_description()}
									kind="primary"
								/>
							</div>
						{/if}
						<DataTable
							size="short"
							headers={[
								{ key: 'fingerprint', value: m.saml_certificates_fingerprint() },
								{ key: 'state', value: m.signing_keys_state() },
								{ key: 'createdAt', value: m.created_at() },
								{ key: 'activatedAt', value: m.signing_keys_activated() },
								{ key: 'notAfter', value: m.saml_certificates_expires() },
								{ key: 'actions', empty: true, value: m.actions(), columnAlign: 'end' }
							]}
							rows={certificates}
						>
							<svelte:fragment slot="cell" let:row let:cell>
								{#if cell.key === 'fingerprint'}
									<code class="fingerprint">{row.fingerprint}</code>
								{:else if cell.key === 'state'}
									{#if row.state !== null}
										<Tag size="sm" type={TAG_TYPES[row.state]}>{LABELS[row.state]()}</Tag>
									{/if}
								{:else if cell.key === 'createdAt'}
									<span class="secondary">{row.createdAt ? formatDate(row.createdAt) : ''}</span>
								{:else if cell.key === 'activatedAt'}
									<span class="secondary">{row.activatedAt ? formatDate(row.activatedAt) : ''}</span>
								{:else if cell.key === 'notAfter'}
									<span class="secondary">{row.notAfter ? formatDate(row.notAfter) : ''}</span>
								{:else if cell.key === 'actions'}
									<div class="actions">
										{#if row.state !== 'retired'}
											<CopyButton value={row.pem} />
										{/if}
										{#if row.state === 'pending' && mayWrite}
											<ConfirmForm
												form={activateSamlCertificate.for(row.id)}
												success={() => m.saml_certificates_activated()}
												label={m.saml_certificates_activate()}
												title={m.saml_certificates_activate_title()}
												description={m.saml_certificates_activate_description()}
												kind="primary"
											/>
											<ConfirmForm
												form={cancelSamlCertificateRotation.for(row.id)}
												success={() => m.saml_certificates_cancelled()}
												label={m.saml_certificates_cancel()}
												title={m.saml_certificates_cancel_title()}
												description={m.saml_certificates_cancel_description()}
											/>
										{/if}
									</div>
								{/if}
							</svelte:fragment>
						</DataTable>
					</Stack>
				{/snippet}
			</Deferred>
		</Stack>
	</section>
</Stack>

<style>
	.title-row {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.section {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		overflow-wrap: anywhere;
	}

	.fingerprint {
		display: block;
		max-width: 16rem;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
