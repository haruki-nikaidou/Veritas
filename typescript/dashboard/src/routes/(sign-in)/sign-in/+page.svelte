<script lang="ts">
	import { page } from '$app/state';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.sign_in_title()}</h1></Card.Title>
	</Card.Header>
	<Card.Content
		class="flex flex-col gap-6"
		onsubmitcapture={(event) => {
			ceremonyError = null;
			submitted = event.target;
		}}
	>
		{#if expired}
			<Alert.Root><Alert.Description>{m.sign_in_expired()}</Alert.Description></Alert.Root>
		{/if}
		<FormAlert {issues} />

		<form {...identify}>
			<input {...identify.fields.return_to.as('hidden', returnTo)} />
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="identifier">{m.sign_in_identifier()}</Field.FieldLabel>
					<!-- svelte-ignore a11y_autofocus -->
					<Input
						id="identifier"
						{...identify.fields.identifier.as('text')}
						autocomplete="username webauthn"
						autocapitalize="none"
						spellcheck="false"
						required
						autofocus
					/>
				</Field.Field>
				<Button type="submit">{m.sign_in_continue()}</Button>
			</Field.FieldGroup>
		</form>

		<Field.FieldSeparator>{m.sign_in_or()}</Field.FieldSeparator>

		<div class="flex flex-col gap-3">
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
	</Card.Content>
</Card.Root>
