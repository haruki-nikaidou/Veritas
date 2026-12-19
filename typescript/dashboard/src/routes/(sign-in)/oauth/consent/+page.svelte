<script lang="ts">
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { answerConsent, consentRequest } from '#lib/oauth.remote.js';
	import { scopeLabel } from '#lib/oauth.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await consentRequest(request));
</script>

<Card.Root>
	<Card.Header>
		<!-- An administrator-given URL on another origin. -->
		{#if data.iconUrl !== null}
			<img src={data.iconUrl} alt="" class="size-12 rounded-md" referrerpolicy="no-referrer" />
		{/if}
		<Card.Title><h1>{m.oauth_consent_title({ application: data.applicationName })}</h1></Card.Title>
		<Card.Description>{m.oauth_consent_signed_in_as({ name: data.memberName })}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-2 text-sm">
		<p>{m.oauth_consent_scopes()}</p>
		<ul class="list-disc ps-5">
			{#each data.scopes as scope (scope)}
				<li>{scopeLabel(scope)}</li>
			{/each}
		</ul>
	</Card.Content>
	<!-- The answer is a redirect to the application's origin. -->
	<Card.Footer>
		<form {...answerConsent} class="flex w-full flex-col gap-2">
			<input {...answerConsent.fields.request.as('hidden', request)} />
			<Button {...answerConsent.fields.answer.as('submit', 'allow')} class="w-full">{m.oauth_consent_allow()}</Button>
			<Button {...answerConsent.fields.answer.as('submit', 'deny')} variant="outline" class="w-full">
				{m.oauth_consent_deny()}
			</Button>
		</form>
	</Card.Footer>
</Card.Root>
