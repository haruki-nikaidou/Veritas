<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** What a SAML service provider is configured with: this identity provider's entity ID and endpoints. */
	let {
		entityId,
		metadataUrl,
		ssoUrl,
		sloUrl,
		id
	}: { entityId: string; metadataUrl: string; ssoUrl: string; sloUrl: string; id: string } = $props();
</script>

{#snippet copyField(fieldId: string, label: string, value: string, hint?: string)}
	<div class="copy-field">
		<TextInput id={fieldId} labelText={label} helperText={hint ?? ''} {value} readonly />
		<CopyButton {value} />
	</div>
{/snippet}

{@render copyField(
	`${id}-idp-metadata-url`,
	m.application_saml_idp_metadata_url(),
	metadataUrl,
	m.application_saml_idp_metadata_url_hint()
)}
{@render copyField(`${id}-idp-entity-id`, m.application_saml_idp_entity_id(), entityId)}
{@render copyField(`${id}-idp-sso-url`, m.application_saml_idp_sso_url(), ssoUrl)}
{@render copyField(`${id}-idp-slo-url`, m.application_saml_idp_slo_url(), sloUrl)}

<style>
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
</style>
