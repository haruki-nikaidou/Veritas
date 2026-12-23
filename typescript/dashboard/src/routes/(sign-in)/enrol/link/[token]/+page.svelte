<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { startEnrolmentFromLink } from '#lib/enrol.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	// Nothing is loaded: a link previewer opening the page must not use the link up.

	// This page's own instance, dropped when it unmounts: coming back shows none of its old refusals.
	const start = startEnrolmentFromLink.for('page');
</script>

<PageTitle parts={[m.enrolment_link_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.enrolment_link_title()}</Heading>
			<p class="description">{m.enrolment_link_description()}</p>
		</Stack>
		<FormAlert issues={start.fields.allIssues()} />
		<form {...start}>
			<input {...start.fields.token.as('hidden', page.params.token ?? '')} />
			<Button type="submit" fullWidth>{m.enrolment_link_continue()}</Button>
		</form>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}
</style>
