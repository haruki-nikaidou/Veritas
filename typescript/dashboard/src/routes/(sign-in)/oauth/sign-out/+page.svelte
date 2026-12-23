<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { answerLogout, logoutRequest } from '#lib/oauth.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await logoutRequest(request));
</script>

<PageTitle parts={[m.nav_sign_out()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<!-- An administrator-given URL on another origin. -->
			{#if data.iconUrl !== null}
				<img src={data.iconUrl} alt="" referrerpolicy="no-referrer" />
			{/if}
			<Heading type="heading-03">{m.oauth_sign_out_title({ site: page.data.site.name })}</Heading>
			<p class="description">
				{data.applicationName === null
					? m.oauth_sign_out_description_unknown()
					: m.oauth_sign_out_description({ application: data.applicationName })}
			</p>
		</Stack>
		<!-- The answer may be a redirect to the application's origin. -->
		<form {...answerLogout}>
			<input {...answerLogout.fields.request.as('hidden', request)} />
			<Button {...answerLogout.fields.answer.as('submit', 'confirm')} fullWidth>
				{m.oauth_sign_out_confirm()}
			</Button>
			<Button {...answerLogout.fields.answer.as('submit', 'decline')} kind="tertiary" fullWidth>
				{m.oauth_sign_out_decline()}
			</Button>
		</form>
	</Stack>
</Tile>

<style>
	img {
		width: var(--cds-spacing-09);
		height: var(--cds-spacing-09);
		border-radius: var(--cds-spacing-02);
	}

	.description {
		color: var(--cds-text-secondary);
	}

	form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-04);
	}
</style>
