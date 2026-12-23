<script lang="ts">
	import { page } from '$app/state';
	import { InlineNotification } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
</script>

<PageTitle parts={[page.error?.message || String(page.status)]} />

<Page size="md">
	<InlineNotification
		kind="error"
		lowContrast
		hideCloseButton
		title={String(page.status)}
		subtitle={page.error?.message ?? ''}
	/>
</Page>
