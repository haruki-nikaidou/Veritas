<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, ListItem, Stack, Tile, UnorderedList } from 'carbon-components-svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { answerConsent, consentRequest } from '#lib/oauth.remote.js';
	import { scopeLabel } from '#lib/oauth.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await consentRequest(request));
</script>

<PageTitle parts={[m.oauth_consent_title({ application: data.applicationName })]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<!-- An administrator-given URL on another origin. -->
			{#if data.iconUrl !== null}
				<img src={data.iconUrl} alt="" referrerpolicy="no-referrer" />
			{/if}
			<Heading type="heading-03">{m.oauth_consent_title({ application: data.applicationName })}</Heading>
			<p class="description">{m.oauth_consent_signed_in_as({ name: data.memberName })}</p>
		</Stack>
		<Stack gap={3}>
			<p>{m.oauth_consent_scopes()}</p>
			<UnorderedList>
				{#each data.scopes as scope (scope)}
					<ListItem>{scopeLabel(scope)}</ListItem>
				{/each}
			</UnorderedList>
		</Stack>
		<!-- The answer is a redirect to the application's origin. -->
		<form {...answerConsent}>
			<input {...answerConsent.fields.request.as('hidden', request)} />
			<Button {...answerConsent.fields.answer.as('submit', 'allow')} fullWidth>{m.oauth_consent_allow()}</Button>
			<Button {...answerConsent.fields.answer.as('submit', 'deny')} kind="tertiary" fullWidth>
				{m.oauth_consent_deny()}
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
