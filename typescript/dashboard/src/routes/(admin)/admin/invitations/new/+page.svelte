<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { page } from '$app/state';
	import { dateInputValue, formatDate } from '#lib/admin.js';
	import CopyButton from '#lib/components/copy-button.svelte';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import {
		createIndividualInvitation,
		createPublicInvitation,
		invitationDefaults
	} from '#lib/invitations.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const defaults = $derived(await invitationDefaults(page.url.searchParams.get('group')));

	/** The last invitation either form created. */
	let created = $state<{ link: string; expiresAt: Date } | null>(null);

	// The new link shows below, to copy before it is gone.
	function show(result: { link: string; expiresAt: Date }) {
		created = result;
		return null;
	}
	toastForm(() => createIndividualInvitation, show);
	toastForm(() => createPublicInvitation, show);
</script>

{#snippet expiry(id: string, field: RemoteFormField<string>)}
	<Field.Field>
		<Field.FieldLabel for={id}>{m.invitation_expiry()}</Field.FieldLabel>
		<DateTimePicker {id} name={field.as('text').name} value={dateInputValue(defaults.defaultExpiry)} required />
		<Field.FieldDescription>{m.date_hint()}</Field.FieldDescription>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-8">
	<h1 class="text-2xl font-semibold">{m.invitation_create()}</h1>

	{#if created !== null}
		<Alert.Root>
			<Alert.Title>{m.invitation_created()}</Alert.Title>
			<Alert.Description class="flex flex-col gap-3">
				<p>{m.invitation_created_once({ date: formatDate(created.expiresAt) })}</p>
				<div class="flex w-full gap-2">
					<Input value={created.link} readonly aria-label={m.invitation_link()} />
					<CopyButton value={created.link} />
				</div>
			</Alert.Description>
		</Alert.Root>
	{/if}

	<div class="grid gap-6 lg:grid-cols-2">
		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.invitation_kind_individual()}</h2></Card.Title>
				<Card.Description>{m.invitation_individual_description()}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form {...createIndividualInvitation}>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="email">{m.invitation_email()}</Field.FieldLabel>
							<Input id="email" {...createIndividualInvitation.fields.email.as('email')} autocomplete="off" />
							<Field.FieldDescription>{m.invitation_email_hint()}</Field.FieldDescription>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="username">{m.members_username()}</Field.FieldLabel>
							<Input
								id="username"
								{...createIndividualInvitation.fields.username.as('text')}
								autocomplete="off"
								autocapitalize="none"
								spellcheck="false"
							/>
							<Field.FieldDescription>{m.invitation_username_hint()}</Field.FieldDescription>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="display_name">{m.member_display_name()}</Field.FieldLabel>
							<Input id="display_name" {...createIndividualInvitation.fields.display_name.as('text')} autocomplete="off" />
						</Field.Field>
						{@render expiry('individual-expires', createIndividualInvitation.fields.expires_at)}
						<Button type="submit" class="self-start">{m.invitation_create()}</Button>
					</Field.FieldGroup>
				</form>
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.invitation_kind_public()}</h2></Card.Title>
				<Card.Description>{m.invitation_public_description()}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form {...createPublicInvitation}>
					<Field.FieldGroup>
						<GroupField
							name={createPublicInvitation.fields.group_id.as('text').name}
							label={m.grant_group()}
							group={defaults.group}
						/>
						<Field.Field>
							<Field.FieldLabel for="max_uses">{m.invitation_max_uses()}</Field.FieldLabel>
							<Input id="max_uses" {...createPublicInvitation.fields.max_uses.as('text')} type="number" min="1" step="1" />
							<Field.FieldDescription>{m.invitation_max_uses_hint()}</Field.FieldDescription>
						</Field.Field>
						{@render expiry('public-expires', createPublicInvitation.fields.expires_at)}
						<Button type="submit" class="self-start">{m.invitation_create()}</Button>
					</Field.FieldGroup>
				</form>
			</Card.Content>
		</Card.Root>
	</div>
</div>
