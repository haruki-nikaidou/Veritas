<script lang="ts">
	import RecurringPage from '#lib/components/recurring-page.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<RecurringPage kind="subscription" {data} />
