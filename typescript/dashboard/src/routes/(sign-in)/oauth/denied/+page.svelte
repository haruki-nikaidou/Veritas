<script lang="ts">
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { deniedRequest, leaveDenied } from '#lib/oauth.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	const request = $derived(page.url.searchParams.get('request') ?? '');
	const data = $derived(await deniedRequest(request));
</script>

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.oauth_denied_title({ application: data.applicationName })}</h1></Card.Title>
		<Card.Description>{m.oauth_denied_description()}</Card.Description>
	</Card.Header>
	<!-- Going back is a redirect to the application's origin. -->
	<Card.Footer>
		<form {...leaveDenied} class="flex w-full flex-col gap-2">
			<input {...leaveDenied.fields.request.as('hidden', request)} />
			<Button {...leaveDenied.fields.answer.as('submit', 'cancel')} class="w-full">
				{m.oauth_denied_back({ application: data.applicationName })}
			</Button>
			<Button {...leaveDenied.fields.answer.as('submit', 'switch')} variant="outline" class="w-full">
				{m.oauth_denied_switch()}
			</Button>
		</form>
	</Card.Footer>
</Card.Root>
