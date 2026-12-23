<script lang="ts">
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { upstreamMessage } from '#lib/upstream.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.upstream_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.upstream_title()}</Heading>
			<p class="description">{upstreamMessage(data.outcome)}</p>
		</Stack>
		<Stack gap={4}>
			{#if data.enrolling}
				<Button href="/enrol" fullWidth>{m.upstream_back_to_enrol()}</Button>
			{/if}
			<Button href="/sign-in" kind="tertiary" fullWidth>{m.sign_in_back()}</Button>
		</Stack>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}
</style>
