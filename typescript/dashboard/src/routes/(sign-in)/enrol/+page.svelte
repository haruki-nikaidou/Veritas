<script lang="ts">
	import FormAlert from '#lib/components/form-alert.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import UpstreamButtons from '#lib/components/upstream-buttons.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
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

<Card.Root>
	<Card.Header>
		<Card.Title><h1>{m.enrol_title()}</h1></Card.Title>
		<Card.Description>{m.enrol_description()}</Card.Description>
	</Card.Header>
	<Card.Content
		class="flex flex-col gap-6"
		onsubmitcapture={(event) => {
			ceremonyError = null;
			submitted = event.target;
		}}
	>
		<FormAlert {issues} />

		<form {...names.enhance(keepValues)}>
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="username">{m.enrol_username()}</Field.FieldLabel>
					{#if data.usernameFixed}
						<p id="username" class="font-medium">{data.username}</p>
						<input {...names.fields.username.as('hidden', data.username)} />
						<Field.FieldDescription>{m.enrol_username_fixed()}</Field.FieldDescription>
					{:else}
						<!-- svelte-ignore a11y_autofocus -->
						<Input
							id="username"
							{...names.fields.username.as('text', data.username)}
							autocomplete="username"
							autocapitalize="none"
							spellcheck="false"
							required
							autofocus={data.methods.length === 0}
						/>
					{/if}
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="display_name">{m.enrol_display_name()}</Field.FieldLabel>
					<Input id="display_name" {...names.fields.display_name.as('text', data.displayName)} autocomplete="name" />
					<Field.FieldDescription>{m.enrol_display_name_hint()}</Field.FieldDescription>
				</Field.Field>
				<Button type="submit" variant={data.methods.length === 0 ? 'default' : 'outline'}>
					{m.enrol_save()}
				</Button>
			</Field.FieldGroup>
		</form>

		{#if data.methods.length === 0}
			<p class="text-sm text-muted-foreground">{m.enrol_pick_username()}</p>
		{:else}
			<Field.FieldSeparator>{m.enrol_credential()}</Field.FieldSeparator>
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
						<Field.FieldGroup>
							<Field.Field>
								<Field.FieldLabel for="password">{m.enrol_password()}</Field.FieldLabel>
								<Input
									id="password"
									{...password.fields._password.as('password')}
									autocomplete="new-password"
									required
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="confirm">{m.enrol_password_confirm()}</Field.FieldLabel>
								<Input
									id="confirm"
									{...password.fields._confirm.as('password')}
									autocomplete="new-password"
									required
								/>
							</Field.Field>
							<Button type="submit" variant="outline">{m.enrol_password_set()}</Button>
						</Field.FieldGroup>
					</form>
				{:else if method === 'upstream'}
					<UpstreamButtons providers={data.providers} form={upstream} provider={upstream.fields.provider} />
				{/if}
			{/each}
		{/if}
	</Card.Content>
</Card.Root>
