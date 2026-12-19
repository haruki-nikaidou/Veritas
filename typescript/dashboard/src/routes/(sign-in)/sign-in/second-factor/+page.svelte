<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.second_factor_title()}</h1></Card.Title>
		<Card.Description>{m.second_factor_description()}</Card.Description>
	</Card.Header>
	<Card.Content
		class="flex flex-col gap-6"
		onsubmitcapture={(event) => {
			ceremonyError = null;
			submitted = event.target;
		}}
	>
		<FormAlert {issues} />
		{#each data.methods as method, index (method)}
			{#if index > 0}
				<Field.FieldSeparator>{m.sign_in_or()}</Field.FieldSeparator>
			{/if}
			{#if method === 'totp'}
				<form {...totp}>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="totp">{m.second_factor_totp()}</Field.FieldLabel>
							<!-- svelte-ignore a11y_autofocus -->
							<Input
								id="totp"
								{...totp.fields.code.as('text')}
								inputmode="numeric"
								autocomplete="one-time-code"
								required
								autofocus={index === 0}
							/>
						</Field.Field>
						<Button type="submit">{m.sign_in_continue()}</Button>
					</Field.FieldGroup>
				</form>
			{:else if method === 'recovery_code'}
				<form {...recoveryCode}>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="recovery">{m.second_factor_recovery_code()}</Field.FieldLabel>
							<!-- svelte-ignore a11y_autofocus -->
							<Input
								id="recovery"
								{...recoveryCode.fields.code.as('text')}
								autocomplete="one-time-code"
								autocapitalize="none"
								spellcheck="false"
								required
								autofocus={index === 0}
							/>
							<Field.FieldDescription>{m.second_factor_recovery_hint()}</Field.FieldDescription>
						</Field.Field>
						<Button type="submit" variant="outline">{m.sign_in_continue()}</Button>
					</Field.FieldGroup>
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
	</Card.Content>
	<Card.Footer>
		<Button href="/sign-in" variant="link">{m.sign_in_start_over()}</Button>
	</Card.Footer>
</Card.Root>
