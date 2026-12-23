<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, Link, Stack, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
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

<PageTitle parts={[m.magic_link_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.magic_link_title()}</Heading>
			<p class="description">
				{data.state === 'confirm' ? m.magic_link_confirm({ username: data.username }) : message}
			</p>
		</Stack>
		<FormAlert {issues} />
		{#if data.state === 'confirm' && !issues?.length}
			<form {...confirm}>
				<input {...confirm.fields.token.as('hidden', page.params.token ?? '')} />
				<Button type="submit" fullWidth>{m.magic_link_confirm_button()}</Button>
			</form>
		{/if}
		<div>
			<Link href="/sign-in">{m.sign_in_back()}</Link>
		</div>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}
</style>
