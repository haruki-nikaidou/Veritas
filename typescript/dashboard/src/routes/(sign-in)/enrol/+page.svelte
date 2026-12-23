<script lang="ts">
	import { Button, Heading, PasswordInput, Stack, TextInput, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import { enrolPasskey, enrolPasskeyOptions, enrolPassword, enrolUpstream, nameEnrolment } from '#lib/enrol.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { alertIssues } from '#lib/passkey.js';
	import { keepValues } from '#lib/remote-form.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// This page's own instances, dropped when it unmounts: coming back shows none of their old refusals.
	const names = nameEnrolment.for('page');
	const password = enrolPassword.for('page');
	const upstream = enrolUpstream.for('page');

	let ceremonyError = $state<string | null>(null);
	/** The form submitted last on this page. */
	let submitted = $state<EventTarget | null>(null);
	const issues = $derived(alertIssues(ceremonyError, [names, password, upstream], submitted));
</script>

<PageTitle parts={[m.enrol_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.enrol_title()}</Heading>
			<p class="description">{m.enrol_description()}</p>
		</Stack>
		<div
			class="body"
			onsubmitcapture={(event) => {
				ceremonyError = null;
				submitted = event.target;
			}}
		>
			<FormAlert {issues} />

			<form {...names.enhance(keepValues)}>
				{#if data.usernameFixed}
					<!-- Shown only: the hidden field submits it. -->
					<TextInput
						id="username"
						labelText={m.enrol_username()}
						value={data.username}
						readonly
						helperText={m.enrol_username_fixed()}
					/>
					<input {...names.fields.username.as('hidden', data.username)} />
				{:else}
					<TextInput
						id="username"
						labelText={m.enrol_username()}
						{...names.fields.username.as('text', data.username)}
						autocomplete="username"
						autocapitalize="none"
						spellcheck="false"
						required
						autofocus={data.methods.length === 0}
					/>
				{/if}
				<TextInput
					id="display_name"
					labelText={m.enrol_display_name()}
					helperText={m.enrol_display_name_hint()}
					{...names.fields.display_name.as('text', data.displayName)}
					autocomplete="name"
				/>
				<Button type="submit" kind={data.methods.length === 0 ? 'primary' : 'tertiary'} fullWidth>
					{m.enrol_save()}
				</Button>
			</form>

			{#if data.methods.length === 0}
				<p class="description">{m.enrol_pick_username()}</p>
			{:else}
				<p class="separator">{m.enrol_credential()}</p>
				{#each data.methods as method (method)}
					{#if method === 'passkey'}
						<PasskeyButton
							mode="enrol"
							label={m.passkey_create()}
							begin={enrolPasskeyOptions}
							finish={enrolPasskey}
							onerror={(message) => (ceremonyError = message)}
						/>
					{:else if method === 'password'}
						<form {...password}>
							<PasswordInput
								id="password"
								labelText={m.enrol_password()}
								showPasswordLabel={m.password_show()}
								hidePasswordLabel={m.password_hide()}
								{...password.fields._password.as('password')}
								autocomplete="new-password"
								required
							/>
							<PasswordInput
								id="confirm"
								labelText={m.enrol_password_confirm()}
								showPasswordLabel={m.password_show()}
								hidePasswordLabel={m.password_hide()}
								{...password.fields._confirm.as('password')}
								autocomplete="new-password"
								required
							/>
							<Button type="submit" kind="tertiary" fullWidth>{m.enrol_password_set()}</Button>
						</form>
					{:else if method === 'upstream'}
						<UpstreamButtons providers={data.providers} form={upstream} provider={upstream.fields.provider} />
					{/if}
				{/each}
			{/if}
		</div>
	</Stack>
</Tile>

<style>
	.description {
		color: var(--cds-text-secondary);
	}

	.body,
	form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	/* A labelled rule between the name and the ways to sign in. */
	.separator {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-04);
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
	}

	.separator::before,
	.separator::after {
		content: '';
		flex: 1;
		border-top: 1px solid var(--cds-border-subtle);
	}
</style>
