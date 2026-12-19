<script lang="ts">
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { answerLogout, logoutRequest } from '#lib/oauth.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await logoutRequest(request));
</script>

<Card.Root>
	<Card.Header>
		<!-- An administrator-given URL on another origin. -->
		{#if data.iconUrl !== null}
			<img src={data.iconUrl} alt="" class="size-12 rounded-md" referrerpolicy="no-referrer" />
		{/if}
		<Card.Title><h1>{m.oauth_sign_out_title({ site: page.data.site.name })}</h1></Card.Title>
		<Card.Description>
			{data.applicationName === null
				? m.oauth_sign_out_description_unknown()
				: m.oauth_sign_out_description({ application: data.applicationName })}
		</Card.Description>
	</Card.Header>
	<!-- The answer may be a redirect to the application's origin. -->
	<Card.Footer>
		<form {...answerLogout} class="flex w-full flex-col gap-2">
			<input {...answerLogout.fields.request.as('hidden', request)} />
			<Button {...answerLogout.fields.answer.as('submit', 'confirm')} class="w-full">
				{m.oauth_sign_out_confirm()}
			</Button>
			<Button {...answerLogout.fields.answer.as('submit', 'decline')} variant="outline" class="w-full">
				{m.oauth_sign_out_decline()}
			</Button>
		</form>
	</Card.Footer>
</Card.Root>
