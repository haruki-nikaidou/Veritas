<script lang="ts">
	import { page } from '$app/state';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { confirmMagicLink } from '#lib/sign-in.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// This page's own instance, dropped when it unmounts: coming back shows none of its old refusals.
	const confirm = confirmMagicLink.for('page');
	const issues = $derived(confirm.fields.allIssues());

	const message = $derived(
		{
			confirm: '',
			expired: m.magic_link_expired(),
			rejected: m.magic_link_rejected(),
			wrong_browser: m.magic_link_wrong_browser()
		}[data.state]
	);
</script>

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.magic_link_title()}</h1></Card.Title>
		{#if data.state === 'confirm'}
			<Card.Description>{m.magic_link_confirm({ username: data.username })}</Card.Description>
		{:else}
			<Card.Description>{message}</Card.Description>
		{/if}
	</Card.Header>
	<Card.Content class="flex flex-col gap-6">
		<FormAlert {issues} />
		{#if data.state === 'confirm' && !issues?.length}
			<form {...confirm}>
				<input {...confirm.fields.token.as('hidden', page.params.token ?? '')} />
				<Button type="submit" class="w-full">{m.magic_link_confirm_button()}</Button>
			</form>
		{/if}
	</Card.Content>
	<Card.Footer>
		<Button href="/sign-in" variant="link">{m.sign_in_back()}</Button>
	</Card.Footer>
</Card.Root>
