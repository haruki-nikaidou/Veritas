<script lang="ts">
	import RecurringForm from '#lib/components/recurring-form.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<!-- Its own page, without the Scheduled tabs. -->
<RecurringForm kind="subscription" {data} hideInvestment />
