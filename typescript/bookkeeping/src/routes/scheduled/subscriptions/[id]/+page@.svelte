<script lang="ts">
	import RecurringForm from '#lib/components/recurring-form.svelte';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();
</script>

<!-- Its own page, without the Scheduled tabs; made anew for another payment. -->
{#key data.payment?.id}
	<RecurringForm kind="subscription" {data} {form} />
{/key}
