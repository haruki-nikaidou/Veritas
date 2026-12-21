<script lang="ts">
	import { Button } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';
	import type { Snippet } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues, type FormInstance } from '#lib/remote-form.js';

	/**
	 * One button per upstream provider, submitting the page's remote form
	 * `form` with the chosen `provider` (and the hidden fields in `children`,
	 * for a page that begins the flow). The form redirects to the provider;
	 * why it was refused is the page's to show.
	 */
	let {
		providers,
		form,
		provider,
		children
	}: {
		providers: { id: string; displayName: string }[];
		form: FormInstance;
		provider: RemoteFormField<string>;
		children?: Snippet;
	} = $props();
</script>

{#if providers.length > 0}
	<form {...form.enhance(keepValues)}>
		{@render children?.()}
		{#each providers as { id, displayName } (id)}
			<Button {...provider.as('submit', id)} kind="tertiary" fullWidth>
				{m.upstream_continue_with({ provider: displayName })}
			</Button>
		{/each}
	</form>
{/if}

<style>
	form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-04);
	}
</style>