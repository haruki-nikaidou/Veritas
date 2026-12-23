<script lang="ts">
	import { Button, Heading, Link, Stack, TextInput, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { alertIssues } from '#lib/passkey.js';
	import {
		checkRecoveryCode,
		checkTotp,
		finishPasskeySignIn,
		passkeySignInOptions
	} from '#lib/sign-in.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// This page's own instances, dropped when it unmounts: coming back shows none of their old refusals.
	const totp = checkTotp.for('page');
	const recoveryCode = checkRecoveryCode.for('page');

	let ceremonyError = $state<string | null>(null);
	/** The form submitted last on this page. */
	let submitted = $state<EventTarget | null>(null);
	const issues = $derived(alertIssues(ceremonyError, [totp, recoveryCode], submitted));
</script>

<PageTitle parts={[m.second_factor_title()]} />

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{m.second_factor_title()}</Heading>
			<p class="description">{m.second_factor_description()}</p>
		</Stack>
		<div
			class="body"
			onsubmitcapture={(event) => {
				ceremonyError = null;
				submitted = event.target;
			}}
		>
			<FormAlert {issues} />
			{#each data.methods as method, index (method)}
				{#if index > 0}
					<p class="separator">{m.sign_in_or()}</p>
				{/if}
				{#if method === 'totp'}
					<form {...totp}>
						<TextInput
							id="totp"
							labelText={m.second_factor_totp()}
							{...totp.fields.code.as('text')}
							inputmode="numeric"
							autocomplete="one-time-code"
							required
							autofocus={index === 0}
						/>
						<Button type="submit" fullWidth>{m.sign_in_continue()}</Button>
					</form>
				{:else if method === 'recovery_code'}
					<form {...recoveryCode}>
						<TextInput
							id="recovery"
							labelText={m.second_factor_recovery_code()}
							helperText={m.second_factor_recovery_hint()}
							{...recoveryCode.fields.code.as('text')}
							autocomplete="one-time-code"
							autocapitalize="none"
							spellcheck="false"
							required
							autofocus={index === 0}
						/>
						<Button type="submit" kind="tertiary" fullWidth>{m.sign_in_continue()}</Button>
					</form>
				{:else if method === 'passkey'}
					<PasskeyButton
						mode="sign-in"
						label={m.passkey_sign_in()}
						begin={passkeySignInOptions}
						finish={finishPasskeySignIn}
						onerror={(message) => (ceremonyError = message)}
					/>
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
