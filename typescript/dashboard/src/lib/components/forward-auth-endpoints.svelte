<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** The forward-auth endpoints a proxy application's reverse proxy asks, with copy buttons. */
	let { endpoint, nginxEndpoint, id }: { endpoint: string; nginxEndpoint: string; id: string } = $props();
</script>

<div class="copy-field">
	<TextInput
		id="{id}-forward-auth"
		labelText={m.application_forward_auth_endpoint()}
		helperText={m.application_forward_auth_endpoint_hint()}
		value={endpoint}
		readonly
	/>
	<CopyButton value={endpoint} />
</div>
<div class="copy-field">
	<TextInput
		id="{id}-forward-auth-nginx"
		labelText={m.application_forward_auth_nginx_endpoint()}
		helperText={m.application_forward_auth_nginx_endpoint_hint()}
		value={nginxEndpoint}
		readonly
	/>
	<CopyButton value={nginxEndpoint} />
</div>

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
