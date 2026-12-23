<script lang="ts">
	import { InlineNotification } from 'carbon-components-svelte';
	import { page } from '$app/state';
	import PageTitle from '#lib/components/page-title.svelte';
</script>

<PageTitle parts={[page.error?.message || String(page.status)]} />

<div class="error">
	<InlineNotification
		kind="error"
		lowContrast
		hideCloseButton
		title={String(page.status)}
		subtitle={page.error?.message ?? ''}
	/>
</div>

<style>
	.error {
		width: 100%;
		max-width: 48rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}
</style>
