<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.method_title()}</h1></Card.Title>
	</Card.Header>
	<Card.Content
		class="flex flex-col gap-6"
		onsubmitcapture={(event) => {
			ceremonyError = null;
			submitted = event.target;
		}}
	>
		<FormAlert {issues} />
		{#each sections as section, index (section)}
			{#if index > 0}
				<Field.FieldSeparator>{m.sign_in_or()}</Field.FieldSeparator>
			{/if}
			{#if section === 'password'}
				<form {...password}>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="password">{m.method_password()}</Field.FieldLabel>
							<!-- svelte-ignore a11y_autofocus -->
							<Input
								id="password"
								{...password.fields._password.as('password')}
								autocomplete="current-password"
								required
								autofocus={index === 0}
							/>
						</Field.Field>
						<Button type="submit">{m.sign_in_continue()}</Button>
					</Field.FieldGroup>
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
							<Field.FieldGroup>
								<Field.Field>
									<Field.FieldLabel for="code">{m.method_email_code()}</Field.FieldLabel>
									<!-- svelte-ignore a11y_autofocus -->
									<Input
										id="code"
										{...emailCode.fields.code.as('text')}
										inputmode="numeric"
										autocomplete="one-time-code"
										required
										autofocus
									/>
									<Field.FieldDescription>{m.method_code_sent()}</Field.FieldDescription>
								</Field.Field>
								<Button type="submit">{m.sign_in_continue()}</Button>
							</Field.FieldGroup>
						</form>
					{/if}
					{#if data.methods.includes('magic_link')}
						<p class="text-sm text-muted-foreground">{m.method_link_sent()}</p>
					{/if}
				{/if}
				<form {...requestCode}>
					<Button type="submit" variant="outline" class="w-full">
						{codeSent ? m.method_email_again() : m.method_email_me()}
					</Button>
				</form>
			{:else if section === 'upstream'}
				<UpstreamButtons providers={data.providers} form={upstream} provider={upstream.fields.provider} />
			{/if}
		{/each}
	</Card.Content>
	<Card.Footer>
		<Button href="/sign-in" variant="link">{m.sign_in_start_over()}</Button>
	</Card.Footer>
</Card.Root>
