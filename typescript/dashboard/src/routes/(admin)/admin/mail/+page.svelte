<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { IconMail } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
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
</script>

{#snippet senderFields(id: string, fields: SenderFields, sender?: Sender)}
	<Field.Field>
		<Field.FieldLabel for="{id}-name">{m.mail_sender_name()}</Field.FieldLabel>
		<Input id="{id}-name" {...fields.name.as('text', sender?.name ?? '')} autocomplete="off" required />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-address">{m.mail_sender_address()}</Field.FieldLabel>
		<Input id="{id}-address" {...fields.address.as('email', sender?.address ?? '')} autocomplete="off" required />
	</Field.Field>
	<div class="grid grid-cols-[1fr_8rem] gap-3">
		<Field.Field>
			<Field.FieldLabel for="{id}-host">{m.mail_sender_host()}</Field.FieldLabel>
			<Input
				id="{id}-host"
				{...fields.host.as('text', sender?.host ?? '')}
				autocomplete="off"
				spellcheck="false"
				required
			/>
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="{id}-port">{m.mail_sender_port()}</Field.FieldLabel>
			<Input
				id="{id}-port"
				{...fields.port.as('number', sender?.port ?? 587)}
				min="1"
				max="65535"
				step="1"
				required
			/>
		</Field.Field>
	</div>
	<Field.Field>
		<Field.FieldLabel for="{id}-tls">{m.mail_sender_tls()}</Field.FieldLabel>
		<FormSelect
			id="{id}-tls"
			name={fields.tls_mode.as('text').name}
			value={sender?.tlsMode ?? 'starttls'}
			items={[
				{ value: 'starttls', label: m.mail_tls_starttls() },
				{ value: 'implicit_tls', label: m.mail_tls_implicit() },
				{ value: 'plaintext', label: m.mail_tls_plaintext() }
			]}
		/>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-remark">{m.mail_sender_remark()}</Field.FieldLabel>
		<Input id="{id}-remark" {...fields.remark.as('text', sender?.remark ?? '')} autocomplete="off" />
	</Field.Field>
{/snippet}

{#snippet loginFields(id: string, fields: LoginFields, required: boolean)}
	<Field.Field>
		<Field.FieldLabel for="{id}-username">{m.mail_sender_username()}</Field.FieldLabel>
		<Input
			id="{id}-username"
			{...fields.username.as('text')}
			autocomplete="off"
			autocapitalize="none"
			spellcheck="false"
			{required}
		/>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-password">{m.mail_sender_password()}</Field.FieldLabel>
		<Input id="{id}-password" {...fields._password.as('password')} autocomplete="new-password" />
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-8">
	<h1 class="text-2xl font-semibold">{m.admin_mail()}</h1>

	{#if !settings.secretKeySet}
		<Alert.Root variant="destructive"><Alert.Description>{m.error_no_login_key()}</Alert.Description></Alert.Root>
	{/if}
	{#if tested !== null}
		<Alert.Root variant={tested.accepted ? 'default' : 'destructive'}>
			<Alert.Title>{tested.accepted ? m.mail_test_accepted() : m.mail_test_refused()}</Alert.Title>
			{#if tested.reply}
				<Alert.Description><code class="text-xs break-all">{tested.reply}</code></Alert.Description>
			{/if}
		</Alert.Root>
	{/if}

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.mail_settings()}</h2></Card.Title>
		</Card.Header>
		<Card.Content>
			<Deferred value={mailSenders()} rows={2}>
				{#snippet children(senders)}
					<form {...updateMailSettings.enhance(keepValues)}>
						<Field.FieldGroup>
							<Field.Field>
								<Field.FieldLabel for="mode">{m.mail_mode()}</Field.FieldLabel>
								<FormSelect
									id="mode"
									name={updateMailSettings.fields.mode.as('text').name}
									value={settings.mode ?? ''}
									disabled={!mayWrite}
									items={[
										{ value: 'mocked', label: m.mail_mode_mocked() },
										{ value: 'smtp', label: m.mail_mode_smtp() }
									]}
								/>
								<Field.FieldDescription>{m.mail_mode_hint()}</Field.FieldDescription>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="notice_sender">{m.mail_notice_sender()}</Field.FieldLabel>
								<FormSelect
									id="notice_sender"
									name={updateMailSettings.fields.notice_sender.as('text').name}
									value={settings.noticeSender ?? ''}
									disabled={!mayWrite}
									items={[
										{ value: '', label: m.mail_notice_sender_none() },
										...senders
											.filter(({ enabled }) => enabled)
											.map((sender) => ({ value: sender.name, label: sender.name }))
									]}
								/>
								<Field.FieldDescription>{m.mail_notice_sender_hint()}</Field.FieldDescription>
							</Field.Field>
							{#if mayWrite}
								<Button type="submit" class="self-start">{m.save()}</Button>
							{/if}
						</Field.FieldGroup>
					</form>
				{/snippet}
			</Deferred>
		</Card.Content>
	</Card.Root>

	<section class="flex flex-col gap-3">
		<div class="flex items-center gap-3">
			<h2 class="text-xl font-semibold">{m.mail_senders()}</h2>
			{#if mayWrite}
				<div class="ms-auto">
					<FormDialog
						form={createMailSender}
						label={m.mail_sender_create()}
						title={m.mail_sender_create()}
						submit={m.mail_sender_create()}
						success={() => m.mail_sender_created()}
						variant="default"
					>
						{@render senderFields('create', createMailSender.fields)}
						{@render loginFields('create', createMailSender.fields, false)}
						<Field.FieldDescription>{m.mail_sender_login_hint()}</Field.FieldDescription>
						<Field.Field orientation="horizontal">
							<Checkbox id="create-enabled" name={createMailSender.fields.enabled.as('checkbox').name} checked />
							<Field.FieldLabel for="create-enabled">{m.mail_sender_enabled()}</Field.FieldLabel>
						</Field.Field>
					</FormDialog>
				</div>
			{/if}
		</div>

		<Deferred value={mailSenders()}>
			{#snippet children(senders)}
				{#if senders.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconMail /></Empty.Media>
							<Empty.Title>{m.mail_senders_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.mail_sender_name()}</Table.Head>
								<Table.Head>{m.mail_sender_address()}</Table.Head>
								<Table.Head>{m.mail_sender_server()}</Table.Head>
								<Table.Head>{m.mail_sender_remark()}</Table.Head>
								<Table.Head><span class="sr-only">{m.members_state()}</span></Table.Head>
								{#if mayWrite}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each senders as sender (sender.id)}
								{@const update = updateMailSender.for(sender.id)}
								{@const login = setMailSenderLogin.for(sender.id)}
								{@const test = testMailSender.for(sender.id)}
								{@const enable = setMailSenderEnabled.for(sender.id)}
								<Table.Row>
									<Table.Cell class="font-medium">{sender.name}</Table.Cell>
									<Table.Cell>{sender.address}</Table.Cell>
									<Table.Cell class="text-muted-foreground">
										{sender.host}:{sender.port}
										{#if sender.tlsMode !== null}· {TLS[sender.tlsMode]()}{/if}
									</Table.Cell>
									<Table.Cell class="text-muted-foreground">{sender.remark}</Table.Cell>
									<Table.Cell>
										<div class="flex flex-wrap gap-1">
											<Badge variant={sender.enabled ? 'default' : 'outline'}>
												{sender.enabled ? m.mail_sender_enabled() : m.mail_sender_disabled()}
											</Badge>
											{#if sender.hasLogin}<Badge variant="secondary">{m.mail_sender_has_login()}</Badge>{/if}
											{#if sender.sendsNotices}<Badge variant="secondary">{m.mail_sender_notices()}</Badge>{/if}
										</div>
									</Table.Cell>
									{#if mayWrite}
										<Table.Cell>
											<div class="flex flex-wrap justify-end gap-2">
												<FormDialog
													form={update}
													label={m.mail_sender_edit()}
													title={m.mail_sender_edit_title({ name: sender.name })}
													submit={m.save()}
													success={() => m.mail_sender_updated()}
												>
													{@render senderFields(`edit-${sender.id}`, update.fields, sender)}
												</FormDialog>
												<FormDialog
													form={login}
													label={m.mail_sender_set_login()}
													title={m.mail_sender_set_login_title({ name: sender.name })}
													submit={m.save()}
													success={() => m.mail_sender_login_done()}
												>
													{@render loginFields(`login-${sender.id}`, login.fields, true)}
												</FormDialog>
												{#if sender.hasLogin}
													<ConfirmForm
														form={removeMailSenderLogin.for(sender.id)}
														label={m.mail_sender_remove_login()}
														title={m.mail_sender_remove_login_title({ name: sender.name })}
														description={m.mail_sender_remove_login_description()}
														success={() => m.mail_sender_login_done()}
													/>
												{/if}
												<FormDialog
													form={test}
													label={m.mail_sender_test()}
													title={m.mail_sender_test_title({ name: sender.name })}
													description={m.mail_sender_test_description()}
													submit={m.mail_sender_test_send()}
													success={(result) => {
														tested = result.tested;
														return null;
													}}
												>
													<Field.Field>
														<Field.FieldLabel for="test-{sender.id}">{m.mail_sender_test_to()}</Field.FieldLabel>
														<Input
															id="test-{sender.id}"
															{...test.fields.to_address.as('email')}
															autocomplete="off"
															required
														/>
													</Field.Field>
												</FormDialog>
												<!-- One component for both: a remounted one would toast the instance's last result again. -->
												<ConfirmForm
													form={enable}
													label={sender.enabled ? m.mail_sender_disable() : m.mail_sender_enable()}
													title={sender.enabled
														? m.mail_sender_disable_title({ name: sender.name })
														: m.mail_sender_enable_title({ name: sender.name })}
													description={sender.enabled
														? m.mail_sender_disable_description()
														: m.mail_sender_enable_description()}
													success={(result) =>
														result.done === 'enabled' ? m.mail_sender_enabled_done() : m.mail_sender_disabled_done()}
													variant={sender.enabled ? 'destructive' : 'outline'}
												>
													<input {...enable.fields.enabled.as('hidden', String(!sender.enabled))} />
												</ConfirmForm>
											</div>
										</Table.Cell>
									{/if}
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			{/snippet}
		</Deferred>
	</section>
</div>
