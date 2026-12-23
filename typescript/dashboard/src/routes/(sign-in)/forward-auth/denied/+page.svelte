<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** The protected host the member may not use, from the query: shown as text only. */
	const host = $derived(page.url.searchParams.get('host') ?? '');
</script>

<PageTitle parts={[host === '' ? m.forward_auth_denied_title_unknown() : m.forward_auth_denied_title({ host })]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">
				{host === '' ? m.forward_auth_denied_title_unknown() : m.forward_auth_denied_title({ host })}
			</Heading>
			<p class="description">{m.forward_auth_denied_description()}</p>
		</Stack>
		<Stack gap={4}>
			<Button href={resolve('/(account)/account/apps')} fullWidth>{m.forward_auth_denied_apps()}</Button>
			<!-- Signing out ends on the sign-in page. -->
			<form method="POST" action={resolve('/sign-out')}>
				<Button type="submit" kind="tertiary" fullWidth>{m.forward_auth_denied_switch()}</Button>
			</form>
		</Stack>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
		overflow-wrap: anywhere;
	}
</style>
