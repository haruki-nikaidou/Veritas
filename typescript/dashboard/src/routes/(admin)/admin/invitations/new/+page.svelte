<script lang="ts">
	import { Button, InlineNotification, Stack, TextInput, Tile } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';
	import { page } from '$app/state';
	import { dateInputValue, formatDate } from '#lib/admin.js';
	import CopyButton from '#lib/components/copy-button.svelte';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import GroupField from '#lib/components/group-field.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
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

<PageTitle parts={[m.invitation_create(), m.admin_invitations()]} />

{#snippet expiry(id: string, field: RemoteFormField<string>)}
	<div>
		<DateTimePicker
			{id}
			name={field.as('text').name}
			value={dateInputValue(defaults.defaultExpiry)}
			labelText={m.invitation_expiry()}
			required
		/>
		<p class="helper">{m.date_hint()}</p>
	</div>
{/snippet}

<Stack gap={7}>
	<h1>{m.invitation_create()}</h1>

	{#if created !== null}
		<Stack gap={3}>
			<InlineNotification
				kind="success"
				lowContrast
				hideCloseButton
				fullWidth
				title={m.invitation_created()}
				subtitle={m.invitation_created_once({ date: formatDate(created.expiresAt) })}
			/>
			<div class="link">
				<TextInput value={created.link} readonly labelText={m.invitation_link()} hideLabel />
				<CopyButton value={created.link} />
			</div>
		</Stack>
	{/if}

	<div class="forms">
		<Tile>
			<Stack gap={6}>
				<Stack gap={2}>
					<h2>{m.invitation_kind_individual()}</h2>
					<p class="muted">{m.invitation_individual_description()}</p>
				</Stack>
				<form {...createIndividualInvitation}>
					<Stack gap={6}>
						<TextInput
							id="email"
							labelText={m.invitation_email()}
							helperText={m.invitation_email_hint()}
							{...createIndividualInvitation.fields.email.as('email')}
							autocomplete="off"
						/>
						<TextInput
							id="username"
							labelText={m.members_username()}
							helperText={m.invitation_username_hint()}
							{...createIndividualInvitation.fields.username.as('text')}
							autocomplete="off"
							autocapitalize="none"
							spellcheck="false"
						/>
						<TextInput
							id="display_name"
							labelText={m.member_display_name()}
							{...createIndividualInvitation.fields.display_name.as('text')}
							autocomplete="off"
						/>
						{@render expiry('individual-expires', createIndividualInvitation.fields.expires_at)}
						<div>
							<Button type="submit">{m.invitation_create()}</Button>
						</div>
					</Stack>
				</form>
			</Stack>
		</Tile>

		<Tile>
			<Stack gap={6}>
				<Stack gap={2}>
					<h2>{m.invitation_kind_public()}</h2>
					<p class="muted">{m.invitation_public_description()}</p>
				</Stack>
				<form {...createPublicInvitation}>
					<Stack gap={6}>
						<GroupField
							name={createPublicInvitation.fields.group_id.as('text').name}
							label={m.grant_group()}
							group={defaults.group}
						/>
						<TextInput
							id="max_uses"
							labelText={m.invitation_max_uses()}
							helperText={m.invitation_max_uses_hint()}
							{...createPublicInvitation.fields.max_uses.as('text')}
							type="number"
							min="1"
							step="1"
						/>
						{@render expiry('public-expires', createPublicInvitation.fields.expires_at)}
						<div>
							<Button type="submit">{m.invitation_create()}</Button>
						</div>
					</Stack>
				</form>
			</Stack>
		</Tile>
	</div>
</Stack>

<style>
	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.muted {
		color: var(--cds-text-secondary);
	}

	.helper {
		margin-block-start: var(--cds-spacing-02);
		color: var(--cds-text-helper);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}

	.link {
		display: flex;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}

	.link > :global(:first-child) {
		flex: 1;
	}

	/* Side by side from Carbon's `lg` breakpoint; stacked below it. */
	.forms {
		display: grid;
		gap: var(--cds-spacing-06);
	}

	@media (min-width: 66rem) {
		.forms {
			grid-template-columns: 1fr 1fr;
			align-items: start;
		}
	}
</style>
