<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, InlineNotification, Stack, TextInput, Tile } from 'carbon-components-svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { alertIssues } from '#lib/passkey.js';
	import {
		beginPasskeySignIn,
		finishPasskeySignIn,
		identify as identifyForm,
		signInUpstream,
		upstreamProviders
	} from '#lib/sign-in.remote.js';

	const providers = $derived(await upstreamProviders());
	const returnTo = $derived(page.url.searchParams.get('return_to') ?? '');
	const expired = $derived(page.url.searchParams.has('expired'));

	// This page's own instances, dropped when it unmounts: coming back shows none of their old refusals.
	const identify = identifyForm.for('page');
	const upstream = signInUpstream.for('page');

	let ceremonyError = $state<string | null>(null);
	/** The form submitted last on this page. */
	let submitted = $state<EventTarget | null>(null);
	const issues = $derived(alertIssues(ceremonyError, [identify, upstream], submitted));
</script>

<PageTitle parts={[m.sign_in_title()]} />

<Tile>
	<Stack gap={6}>
		<Heading type="heading-03">{m.sign_in_title()}</Heading>
		<div
			class="body"
			onsubmitcapture={(event) => {
				ceremonyError = null;
				submitted = event.target;
			}}
		>
			{#if expired}
				<InlineNotification kind="info" lowContrast hideCloseButton subtitle={m.sign_in_expired()} />
			{/if}
			<FormAlert {issues} />

			<form {...identify}>
				<input {...identify.fields.return_to.as('hidden', returnTo)} />
				<TextInput
					id="identifier"
					labelText={m.sign_in_identifier()}
					{...identify.fields.identifier.as('text')}
					autocomplete="username webauthn"
					autocapitalize="none"
					spellcheck="false"
					required
					autofocus
				/>
				<Button type="submit" fullWidth>{m.sign_in_continue()}</Button>
			</form>

			<p class="separator">{m.sign_in_or()}</p>

			<div class="others">
				<PasskeyButton
					mode="sign-in"
					autofill
					label={m.passkey_sign_in()}
					begin={() => beginPasskeySignIn(returnTo)}
					finish={finishPasskeySignIn}
					onerror={(message) => (ceremonyError = message)}
				/>
				<UpstreamButtons {providers} form={upstream} provider={upstream.fields.provider}>
					<input {...upstream.fields.return_to.as('hidden', returnTo)} />
				</UpstreamButtons>
			</div>
		</div>
	</Stack>
</Tile>

<style>
	.body,
	form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.others {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-04);
	}

	/* A labelled rule between the identifier and the other ways in. */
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
