<script lang="ts">
	import { page } from '$app/state';
	import { InlineNotification } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
</script>

<PageTitle parts={[page.error?.message || String(page.status)]} />

<InlineNotification
	kind="error"
	lowContrast
	hideCloseButton
	title={String(page.status)}
	subtitle={page.error?.message || undefined}
/>
