<script lang="ts">
	import PageTitle from '#lib/components/page-title.svelte';
	import RecurringPage from '#lib/components/recurring-page.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.scheduled_subscriptions(), m.nav_scheduled()]} />

<RecurringPage kind="subscription" {data} />
