<script lang="ts">
	import { page } from '$app/state';
	import RecurringForm from '#lib/components/recurring-form.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<!-- Its own page, without the Scheduled tabs; made anew for another payment. -->
{#key page.params.id}
	<RecurringForm kind="subscription" {data} id={page.params.id} hideInvestment />
{/key}
