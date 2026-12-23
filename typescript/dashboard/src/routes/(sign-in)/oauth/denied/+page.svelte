<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { deniedRequest, leaveDenied } from '#lib/oauth.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await deniedRequest(request));
</script>

<PageTitle parts={[m.oauth_denied_title({ application: data.applicationName })]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.oauth_denied_title({ application: data.applicationName })}</Heading>
			<p class="description">{m.oauth_denied_description()}</p>
		</Stack>
		<!-- Going back is a redirect to the application's origin. -->
		<form {...leaveDenied}>
			<input {...leaveDenied.fields.request.as('hidden', request)} />
			<Button {...leaveDenied.fields.answer.as('submit', 'cancel')} fullWidth>
				{m.oauth_denied_back({ application: data.applicationName })}
			</Button>
			<Button {...leaveDenied.fields.answer.as('submit', 'switch')} kind="tertiary" fullWidth>
				{m.oauth_denied_switch()}
			</Button>
		</form>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}

	form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-04);
	}
</style>
