<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, InlineNotification, Stack, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { acceptInvitation, invitation } from '#lib/enrol.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	const token = $derived(page.params.token ?? '');
	const data = $derived(await invitation(token));

	// This page's own instance, dropped when it unmounts: coming back shows none of its old refusals.
	const accept = acceptInvitation.for('page');

	const expires = $derived(
		data.expiresAt === null
			? null
			: new Date(data.expiresAt).toLocaleString(getLocale(), { dateStyle: 'medium', timeStyle: 'short' })
	);
</script>

<!-- Not `PageTitle`: this title names the site itself. -->
<svelte:head>
	<title>{m.invitation_title({ site: page.data.site.name })}</title>
</svelte:head>

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.invitation_title({ site: page.data.site.name })}</Heading>
			<p class="description">
				{data.inviterName === null ? m.invitation_by_someone() : m.invitation_by({ name: data.inviterName })}
			</p>
		</Stack>
		<Stack gap={4}>
			{#if data.public && data.groupName !== null}
				<p>{m.invitation_group({ group: data.groupName })}</p>
			{/if}
			{#if data.username !== null}
				<p>{m.invitation_username({ username: data.username })}</p>
			{/if}
			{#if expires !== null}
				<p class="description">{m.invitation_expires({ date: expires })}</p>
			{/if}
		</Stack>
		{#if data.signedInAs !== null}
			<InlineNotification
				kind="info"
				lowContrast
				hideCloseButton
				subtitle={m.invitation_signed_in_as({ name: data.signedInAs })}
			/>
		{/if}
		<FormAlert issues={accept.fields.allIssues()} />
		<form {...accept}>
			<input {...accept.fields.token.as('hidden', token)} />
			<Button type="submit" fullWidth>{m.invitation_accept()}</Button>
		</form>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}
</style>
