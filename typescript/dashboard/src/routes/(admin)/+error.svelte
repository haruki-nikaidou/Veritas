<script lang="ts">
	import { page } from '$app/state';
	import { InlineNotification } from 'carbon-components-svelte';
</script>

<InlineNotification
	kind="error"
	lowContrast
	hideCloseButton
	title={String(page.status)}
	subtitle={page.error?.message || undefined}
/>
