<script lang="ts">
	import { Button, Heading, Link, PasswordInput, Stack, TextInput, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { alertIssues } from '#lib/passkey.js';
	import {
		checkEmailCode,
		checkPassword,
		continueUpstream,
		finishPasskeySignIn,
		passkeySignInOptions,
		requestEmailCode
	} from '#lib/sign-in.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// This page's own instances, dropped when it unmounts: coming back shows none of their old refusals.
	const password = checkPassword.for('page');
	const emailCode = checkEmailCode.for('page');
	const requestCode = requestEmailCode.for('page');
	const upstream = continueUpstream.for('page');

	let ceremonyError = $state<string | null>(null);
	/** The form submitted last on this page. */
	let submitted = $state<EventTarget | null>(null);
	const issues = $derived(alertIssues(ceremonyError, [password, emailCode, requestCode, upstream], submitted));

	/** One section per method, in the configured order; a mailed code and a link share one. */
	const sections = $derived([
		...new Set(data.methods.map((method) => (method === 'magic_link' ? 'email_code' : method)))
	]);
	const codeSent = $derived(requestCode.result !== undefined);
</script>

<PageTitle parts={[m.method_title()]} />

<Tile>
	<Stack gap={6}>
		<Heading type="heading-03">{m.method_title()}</Heading>
		<div
			class="body"
			onsubmitcapture={(event) => {
				ceremonyError = null;
				submitted = event.target;
			}}
		>
			<FormAlert {issues} />
			{#each sections as section, index (section)}
				{#if index > 0}
					<p class="separator">{m.sign_in_or()}</p>
				{/if}
				{#if section === 'password'}
					<form {...password}>
						<PasswordInput
							id="password"
							labelText={m.method_password()}
							showPasswordLabel={m.password_show()}
							hidePasswordLabel={m.password_hide()}
							{...password.fields._password.as('password')}
							autocomplete="current-password"
							required
							autofocus={index === 0}
						/>
						<Button type="submit" fullWidth>{m.sign_in_continue()}</Button>
					</form>
				{:else if section === 'passkey'}
					<PasskeyButton
						mode="sign-in"
						label={m.passkey_sign_in()}
						begin={passkeySignInOptions}
						finish={finishPasskeySignIn}
						onerror={(message) => (ceremonyError = message)}
					/>
				{:else if section === 'email_code'}
					{#if codeSent}
						{#if data.methods.includes('email_code')}
							<form {...emailCode}>
								<TextInput
									id="code"
									labelText={m.method_email_code()}
									helperText={m.method_code_sent()}
									{...emailCode.fields.code.as('text')}
									inputmode="numeric"
									autocomplete="one-time-code"
									required
									autofocus
								/>
								<Button type="submit" fullWidth>{m.sign_in_continue()}</Button>
							</form>
						{/if}
						{#if data.methods.includes('magic_link')}
							<p class="description">{m.method_link_sent()}</p>
						{/if}
					{/if}
					<form {...requestCode}>
						<Button type="submit" kind="tertiary" fullWidth>
							{codeSent ? m.method_email_again() : m.method_email_me()}
						</Button>
					</form>
				{:else if section === 'upstream'}
					<UpstreamButtons providers={data.providers} form={upstream} provider={upstream.fields.provider} />
				{/if}
			{/each}
		</div>
		<div>
			<Link href="/sign-in">{m.sign_in_start_over()}</Link>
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

	/* A labelled rule between two ways in. */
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
