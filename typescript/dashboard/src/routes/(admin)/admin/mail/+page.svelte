<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import {
		Button,
		Checkbox,
		DataTable,
		EmptyState,
		Heading,
		InlineNotification,
		PasswordInput,
		Stack,
		Tag,
		Text,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Email from 'carbon-icons-svelte/lib/Email.svelte';
	import { can } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import {
		createMailSender,
		mailSenders,
		mailSettings,
		removeMailSenderLogin,
		setMailSenderEnabled,
		setMailSenderLogin,
		testMailSender,
		updateMailSender,
		updateMailSettings
	} from '#lib/mail.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const settings = $derived(await mailSettings());
	const mayWrite = $derived(can(data.abilities, 'notification.mail.write'));
	// A test's result stays on the page: the relay's reply is for reading.
	let tested = $state<{ accepted: boolean; reply: string } | null>(null);

	type Sender = Awaited<ReturnType<typeof mailSenders>>[number];

	/** The fields of a sender's form. */
	interface SenderFields {
		name: RemoteFormField<string>;
		address: RemoteFormField<string>;
		host: RemoteFormField<string>;
		port: RemoteFormField<number>;
		tls_mode: RemoteFormField<string>;
		remark: RemoteFormField<string>;
	}

	/** The fields of a sender's login. */
	interface LoginFields {
		username: RemoteFormField<string>;
		_password: RemoteFormField<string>;
	}

	const TLS = {
		starttls: m.mail_tls_starttls,
		implicit_tls: m.mail_tls_implicit,
		plaintext: m.mail_tls_plaintext
	};

	toastForm(
		() => updateMailSettings,
		() => m.mail_saved()
	);

	/** The senders' columns; the actions only for whoever may change them. */
	const headers: DataTableHeader<Sender>[] = $derived([
		{ key: 'name', value: m.mail_sender_name() },
		{ key: 'address', value: m.mail_sender_address() },
		{ key: 'host', value: m.mail_sender_server() },
		{ key: 'remark', value: m.mail_sender_remark() },
		{ key: 'state', empty: true, value: m.members_state() },
		...(mayWrite ? [{ key: 'actions', empty: true as const, value: m.actions() }] : [])
	]);
</script>

<PageTitle parts={[m.admin_mail(), m.nav_admin()]} />

{#snippet senderFields(id: string, fields: SenderFields, sender?: Sender)}
	<TextInput
		id="{id}-name"
		{...fields.name.as('text', sender?.name ?? '')}
		labelText={m.mail_sender_name()}
		autocomplete="off"
		required
	/>
	<TextInput
		id="{id}-address"
		{...fields.address.as('email', sender?.address ?? '')}
		labelText={m.mail_sender_address()}
		autocomplete="off"
		required
	/>
	<div class="host-port">
		<TextInput
			id="{id}-host"
			{...fields.host.as('text', sender?.host ?? '')}
			labelText={m.mail_sender_host()}
			autocomplete="off"
			spellcheck="false"
			required
		/>
		<TextInput
			id="{id}-port"
			{...fields.port.as('number', sender?.port ?? 587)}
			labelText={m.mail_sender_port()}
			min="1"
			max="65535"
			step="1"
			required
		/>
	</div>
	<FormSelect
		id="{id}-tls"
		name={fields.tls_mode.as('text').name}
		labelText={m.mail_sender_tls()}
		value={sender?.tlsMode ?? 'starttls'}
		items={[
			{ value: 'starttls', label: m.mail_tls_starttls() },
			{ value: 'implicit_tls', label: m.mail_tls_implicit() },
			{ value: 'plaintext', label: m.mail_tls_plaintext() }
		]}
	/>
	<TextInput
		id="{id}-remark"
		{...fields.remark.as('text', sender?.remark ?? '')}
		labelText={m.mail_sender_remark()}
		autocomplete="off"
	/>
{/snippet}

{#snippet loginFields(id: string, fields: LoginFields, required: boolean)}
	<TextInput
		id="{id}-username"
		{...fields.username.as('text')}
		labelText={m.mail_sender_username()}
		autocomplete="off"
		autocapitalize="none"
		spellcheck="false"
		{required}
	/>
	<PasswordInput
		id="{id}-password"
		{...fields._password.as('password')}
		labelText={m.mail_sender_password()}
		showPasswordLabel={m.password_show()}
		hidePasswordLabel={m.password_hide()}
		autocomplete="new-password"
	/>
{/snippet}

<Stack gap={7}>
	<Heading type="heading-04">{m.admin_mail()}</Heading>

	{#if !settings.secretKeySet}
		<InlineNotification kind="error" lowContrast hideCloseButton title={m.error_no_login_key()} />
	{/if}
	{#if tested !== null}
		<InlineNotification
			kind={tested.accepted ? 'success' : 'error'}
			lowContrast
			hideCloseButton
			title={tested.accepted ? m.mail_test_accepted() : m.mail_test_refused()}
		>
			<svelte:fragment slot="subtitleChildren">
				{#if tested.reply}<code class="reply">{tested.reply}</code>{/if}
			</svelte:fragment>
		</InlineNotification>
	{/if}

	<Tile>
		<Stack gap={6}>
			<Text tag="h2" type="heading-03">{m.mail_settings()}</Text>
			<Deferred value={mailSenders()} rows={2}>
				{#snippet children(senders)}
					<form {...updateMailSettings.enhance(keepValues)}>
						<Stack gap={6}>
							<FormSelect
								id="mode"
								name={updateMailSettings.fields.mode.as('text').name}
								labelText={m.mail_mode()}
								helperText={m.mail_mode_hint()}
								value={settings.mode ?? ''}
								disabled={!mayWrite}
								items={[
									{ value: 'mocked', label: m.mail_mode_mocked() },
									{ value: 'smtp', label: m.mail_mode_smtp() }
								]}
							/>
							<FormSelect
								id="notice_sender"
								name={updateMailSettings.fields.notice_sender.as('text').name}
								labelText={m.mail_notice_sender()}
								helperText={m.mail_notice_sender_hint()}
								value={settings.noticeSender ?? ''}
								disabled={!mayWrite}
								items={[
									{ value: '', label: m.mail_notice_sender_none() },
									...senders
										.filter(({ enabled }) => enabled)
										.map((sender) => ({ value: sender.name, label: sender.name }))
								]}
							/>
							{#if mayWrite}
								<div>
									<Button type="submit">{m.save()}</Button>
								</div>
							{/if}
						</Stack>
					</form>
				{/snippet}
			</Deferred>
		</Stack>
	</Tile>

	<Stack tag="section" gap={5}>
		<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="center" gap={5}>
			<Text tag="h2" type="heading-03">{m.mail_senders()}</Text>
			{#if mayWrite}
				<FormDialog
					form={createMailSender}
					label={m.mail_sender_create()}
					title={m.mail_sender_create()}
					submit={m.mail_sender_create()}
					success={() => m.mail_sender_created()}
					kind="primary"
					size="field"
					icon={Add}
				>
					{@render senderFields('create', createMailSender.fields)}
					<Stack gap={5}>
						{@render loginFields('create', createMailSender.fields, false)}
						<Text type="helper-text-01" color="helper">{m.mail_sender_login_hint()}</Text>
					</Stack>
					<Checkbox
						id="create-enabled"
						name={createMailSender.fields.enabled.as('checkbox').name}
						checked
						labelText={m.mail_sender_enabled()}
					/>
				</FormDialog>
			{/if}
		</Stack>

		<Deferred value={mailSenders()}>
			{#snippet children(senders)}
				{#if senders.length === 0}
					<EmptyState size="sm" titleText={m.mail_senders_none()}>
						<svelte:fragment slot="illustration"><Email size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable {headers} rows={senders} size="short">
						<svelte:fragment slot="cell" let:row let:cell>
							{#if cell.key === 'name'}
								<span class="name">{row.name}</span>
							{:else if cell.key === 'host'}
								<span class="muted">
									{row.host}:{row.port}
									{#if row.tlsMode !== null}· {TLS[row.tlsMode]()}{/if}
								</span>
							{:else if cell.key === 'remark'}
								<span class="muted">{row.remark}</span>
							{:else if cell.key === 'state'}
								<Stack orientation="horizontal" wrap="wrap" gap={2}>
									<Tag size="sm" type={row.enabled ? 'green' : 'outline'}>
										{row.enabled ? m.mail_sender_enabled() : m.mail_sender_disabled()}
									</Tag>
									{#if row.hasLogin}<Tag size="sm" type="gray">{m.mail_sender_has_login()}</Tag>{/if}
									{#if row.sendsNotices}<Tag size="sm" type="gray">{m.mail_sender_notices()}</Tag>{/if}
								</Stack>
							{:else if cell.key === 'actions'}
								{@const update = updateMailSender.for(row.id)}
								{@const login = setMailSenderLogin.for(row.id)}
								{@const test = testMailSender.for(row.id)}
								{@const enable = setMailSenderEnabled.for(row.id)}
								<Stack orientation="horizontal" wrap="wrap" justify="end" gap={2}>
									<FormDialog
										form={update}
										label={m.mail_sender_edit()}
										title={m.mail_sender_edit_title({ name: row.name })}
										submit={m.save()}
										success={() => m.mail_sender_updated()}
										kind="ghost"
									>
										{@render senderFields(`edit-${row.id}`, update.fields, row)}
									</FormDialog>
									<FormDialog
										form={login}
										label={m.mail_sender_set_login()}
										title={m.mail_sender_set_login_title({ name: row.name })}
										submit={m.save()}
										success={() => m.mail_sender_login_done()}
										kind="ghost"
									>
										{@render loginFields(`login-${row.id}`, login.fields, true)}
									</FormDialog>
									{#if row.hasLogin}
										<ConfirmForm
											form={removeMailSenderLogin.for(row.id)}
											label={m.mail_sender_remove_login()}
											title={m.mail_sender_remove_login_title({ name: row.name })}
											description={m.mail_sender_remove_login_description()}
											success={() => m.mail_sender_login_done()}
											kind="danger-ghost"
										/>
									{/if}
									<FormDialog
										form={test}
										label={m.mail_sender_test()}
										title={m.mail_sender_test_title({ name: row.name })}
										description={m.mail_sender_test_description()}
										submit={m.mail_sender_test_send()}
										success={(result) => {
											tested = result.tested;
											return null;
										}}
										kind="ghost"
									>
										<TextInput
											id="test-{row.id}"
											{...test.fields.to_address.as('email')}
											labelText={m.mail_sender_test_to()}
											autocomplete="off"
											required
										/>
									</FormDialog>
									<!-- One component for both: a remounted one would toast the instance's last result again. -->
									<ConfirmForm
										form={enable}
										label={row.enabled ? m.mail_sender_disable() : m.mail_sender_enable()}
										title={row.enabled
											? m.mail_sender_disable_title({ name: row.name })
											: m.mail_sender_enable_title({ name: row.name })}
										description={row.enabled
											? m.mail_sender_disable_description()
											: m.mail_sender_enable_description()}
										success={(result) =>
											result.done === 'enabled' ? m.mail_sender_enabled_done() : m.mail_sender_disabled_done()}
										kind={row.enabled ? 'danger-ghost' : 'ghost'}
									>
										<input {...enable.fields.enabled.as('hidden', String(!row.enabled))} />
									</ConfirmForm>
								</Stack>
							{/if}
						</svelte:fragment>
					</DataTable>
				{/if}
			{/snippet}
		</Deferred>
	</Stack>
</Stack>

<style>
	.host-port {
		display: grid;
		grid-template-columns: minmax(0, 1fr) 8rem;
		gap: var(--cds-spacing-05);
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.muted {
		color: var(--cds-text-secondary);
	}

	.reply {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		overflow-wrap: anywhere;
	}
</style>
