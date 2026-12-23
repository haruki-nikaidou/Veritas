<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { errorMessage } from '#lib/oauth.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Why the request can't go back to its application, from the query: a known code picks the text. */
	const message = $derived(errorMessage(page.url.searchParams.get('error')));
</script>

<PageTitle parts={[m.oauth_error_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.oauth_error_title()}</Heading>
			<p class="description">{message}</p>
		</Stack>
		<Button href={resolve('/(account)/account/apps')} fullWidth>{m.oauth_error_apps()}</Button>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}
</style>
