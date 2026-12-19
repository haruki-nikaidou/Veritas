<script lang="ts">
	import { page } from '$app/state';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { startEnrolmentFromLink } from '#lib/enrol.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	// Nothing is loaded: a link previewer opening the page must not use the link up.

	// This page's own instance, dropped when it unmounts: coming back shows none of its old refusals.
	const start = startEnrolmentFromLink.for('page');
</script>

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.enrolment_link_title()}</h1></Card.Title>
		<Card.Description>{m.enrolment_link_description()}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-6">
		<FormAlert issues={start.fields.allIssues()} />
		<form {...start}>
			<input {...start.fields.token.as('hidden', page.params.token ?? '')} />
			<Button type="submit" class="w-full">{m.enrolment_link_continue()}</Button>
		</form>
	</Card.Content>
</Card.Root>
