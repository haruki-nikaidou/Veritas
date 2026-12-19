<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconKey } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberStateBadge from '#lib/components/member-state-badge.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import {
		changeServiceAccountUsername,
		createServiceAccountSecret,
		deleteServiceAccount,
		reinstateServiceAccount,
		renameServiceAccount,
		restoreServiceAccount,
		revokeServiceAccountSecret,
		rotateServiceAccountSecret,
		serviceAccount,
		serviceAccountSecrets,
		suspendServiceAccount
	} from '#lib/service-accounts.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const account = $derived(await serviceAccount(page.params.id ?? ''));
	const mayWrite = $derived(can(data.abilities, 'membership.service_accounts.write'));
	const mayWriteSecrets = $derived(
		can(data.abilities, 'auth.service_account_secrets.write') && account.state !== 'deleted'
	);
	// A new secret stays on the page: it is shown only once.
	let issued = $state<{ name: string; value: string } | null>(null);

	/** Show a new secret instead of toasting it. */
	function show(result: { issued: { name: string; value: string } }): null {
		issued = result.issued;
		return null;
	}
</script>

{#snippet expiry(id: string, field: RemoteFormField<string>)}
	<Field.Field class="w-full">
		<Field.FieldLabel for={id}>{m.service_account_secret_expires()}</Field.FieldLabel>
		<DateTimePicker {id} name={field.as('text').name} />
		<Field.FieldDescription>{m.service_account_secret_expiry_hint()}</Field.FieldDescription>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-8">
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/(admin)/admin/service-accounts')}>{m.admin_service_accounts()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{account.name}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>

	<div class="flex flex-wrap items-center gap-3">
		<h1 class="text-2xl font-semibold">{account.name}</h1>
		<MemberStateBadge state={account.state} />
		{#if mayWrite}
			<div class="ms-auto flex flex-wrap gap-2">
				{#if account.state !== 'deleted'}
					{@const rename = renameServiceAccount.for(account.id)}
					{@const changeUsername = changeServiceAccountUsername.for(account.id)}
					<FormDialog
						form={rename}
						label={m.service_account_rename()}
						title={m.service_account_rename_title({ name: account.name })}
						submit={m.save()}
						success={() => m.service_account_renamed()}
					>
						<Field.Field>
							<Field.FieldLabel for="rename-display-name">{m.member_display_name()}</Field.FieldLabel>
							<Input
								id="rename-display-name"
								{...rename.fields.display_name.as('text', account.displayName)}
								autocomplete="off"
								required
							/>
						</Field.Field>
					</FormDialog>
					<FormDialog
						form={changeUsername}
						label={m.service_account_username()}
						title={m.service_account_username_title({ name: account.name })}
						submit={m.save()}
						success={() => m.service_account_username_changed()}
					>
						<Field.Field>
							<Field.FieldLabel for="change-username">{m.members_username()}</Field.FieldLabel>
							<Input
								id="change-username"
								{...changeUsername.fields.username.as('text', account.username)}
								autocomplete="off"
								autocapitalize="none"
								spellcheck="false"
								required
							/>
						</Field.Field>
					</FormDialog>
				{/if}
				{#if account.state === 'active'}
					<ConfirmForm
						form={suspendServiceAccount.for(account.id)}
						success={() => m.service_account_suspended()}
						label={m.service_account_suspend()}
						title={m.service_account_suspend_title({ name: account.name })}
						description={m.service_account_suspend_description()}
					/>
				{:else if account.state === 'suspended'}
					<ConfirmForm
						form={reinstateServiceAccount.for(account.id)}
						success={() => m.service_account_reinstated()}
						label={m.service_account_reinstate()}
						title={m.service_account_reinstate_title({ name: account.name })}
						description={m.service_account_reinstate_description()}
						variant="outline"
					/>
				{/if}
				{#if account.state === 'deleted'}
					<ConfirmForm
						form={restoreServiceAccount.for(account.id)}
						success={() => m.service_account_restored()}
						label={m.service_account_restore()}
						title={m.service_account_restore_title({ name: account.name })}
						description={m.service_account_restore_description()}
						variant="outline"
					/>
				{:else}
					<ConfirmForm
						form={deleteServiceAccount.for(account.id)}
						success={() => m.service_account_deleted()}
						label={m.service_account_delete()}
						title={m.service_account_delete_title({ name: account.name })}
						description={m.service_account_delete_description()}
					/>
				{/if}
			</div>
		{/if}
	</div>

	{#if issued !== null}
		<Alert.Root>
			<Alert.Title>{m.service_account_secret_issued({ name: issued.name })}</Alert.Title>
			<Alert.Description class="flex flex-col gap-3">
				<p>{m.service_account_secret_issued_once()}</p>
				<div class="flex w-full gap-2">
					<Input value={issued.value} readonly aria-label={m.service_account_secret_value()} />
					<CopyButton value={issued.value} />
				</div>
			</Alert.Description>
		</Alert.Root>
	{/if}

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.member_profile()}</h2></Card.Title>
		</Card.Header>
		<Card.Content>
			<dl class="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
				<dt class="text-muted-foreground">{m.members_username()}</dt>
				<dd>{account.username}</dd>
				<dt class="text-muted-foreground">{m.member_display_name()}</dt>
				<dd>{account.displayName || '—'}</dd>
				<dt class="text-muted-foreground">{m.created_at()}</dt>
				<dd>{account.createdAt ? formatDate(account.createdAt) : '—'}</dd>
				{#if account.deletedAt}
					<dt class="text-muted-foreground">{m.member_deleted_at()}</dt>
					<dd>{formatDate(account.deletedAt)}</dd>
				{/if}
			</dl>
		</Card.Content>
	</Card.Root>

	<Deferred value={serviceAccountSecrets(account.id)} rows={3}>
		{#snippet children(secrets)}
			{#if secrets !== null}
				<section class="flex flex-col gap-3">
					<div class="flex items-center gap-3">
						<h2 class="text-xl font-semibold">{m.service_account_secrets()}</h2>
						{#if mayWriteSecrets}
							{@const create = createServiceAccountSecret.for(account.id)}
							<div class="ms-auto">
								<FormDialog
									form={create}
									success={show}
									label={m.service_account_secret_create()}
									title={m.service_account_secret_create()}
									description={m.service_account_secret_create_description()}
									submit={m.service_account_secret_create()}
									variant="default"
								>
									<Field.Field>
										<Field.FieldLabel for="secret-name">{m.service_account_secret_name()}</Field.FieldLabel>
										<Input id="secret-name" {...create.fields.name.as('text')} autocomplete="off" required />
									</Field.Field>
									{@render expiry('secret-expires', create.fields.expires_at)}
								</FormDialog>
							</div>
						{/if}
					</div>
					{#if secrets.length === 0}
						<Empty.Root class="border border-dashed">
							<Empty.Header>
								<Empty.Media variant="icon"><IconKey /></Empty.Media>
								<Empty.Title>{m.service_account_secrets_none()}</Empty.Title>
							</Empty.Header>
						</Empty.Root>
					{:else}
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.service_account_secret_name()}</Table.Head>
									<Table.Head>{m.created_at()}</Table.Head>
									<Table.Head>{m.service_account_secret_expires()}</Table.Head>
									<Table.Head>{m.service_account_secret_last_used()}</Table.Head>
									{#if mayWriteSecrets}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each secrets as secret (secret.id)}
									{@const rotate = rotateServiceAccountSecret.for(secret.id)}
									{@const revoke = revokeServiceAccountSecret.for(secret.id)}
									<Table.Row>
										<Table.Cell class="font-medium">{secret.name}</Table.Cell>
										<Table.Cell class="text-muted-foreground">
											{secret.createdAt ? formatDate(secret.createdAt) : ''}
										</Table.Cell>
										<Table.Cell class="text-muted-foreground">
											{secret.expiresAt ? formatDate(secret.expiresAt) : m.service_account_secret_never()}
										</Table.Cell>
										<Table.Cell class="text-muted-foreground">
											{secret.lastUsedAt ? formatDate(secret.lastUsedAt) : m.service_account_secret_unused()}
										</Table.Cell>
										{#if mayWriteSecrets}
											<Table.Cell>
												<div class="flex justify-end gap-2">
													<FormDialog
														form={rotate}
														success={show}
														label={m.service_account_secret_rotate()}
														title={m.service_account_secret_rotate_title({ name: secret.name })}
														description={m.service_account_secret_rotate_description()}
														submit={m.service_account_secret_rotate()}
													>
														<input {...rotate.fields.service_account_id.as('hidden', account.id)} />
														<Field.Field>
															<Field.FieldLabel for="overlap-{secret.id}">
																{m.service_account_secret_overlap()}
															</Field.FieldLabel>
															<FormSelect
																id="overlap-{secret.id}"
																name={rotate.fields.overlap.as('text').name}
																value="86400"
																items={[
																	{ value: '0', label: m.service_account_overlap_none() },
																	{ value: '3600', label: m.service_account_overlap_hour() },
																	{ value: '86400', label: m.service_account_overlap_day() }
																]}
															/>
														</Field.Field>
														{@render expiry(`rotate-expires-${secret.id}`, rotate.fields.expires_at)}
													</FormDialog>
													<ConfirmForm
														form={revoke}
														label={m.service_account_secret_revoke()}
														title={m.service_account_secret_revoke_title({ name: secret.name })}
														description={m.service_account_secret_revoke_description()}
														success={() => m.service_account_secret_revoked()}
													>
														<input {...revoke.fields.service_account_id.as('hidden', account.id)} />
													</ConfirmForm>
												</div>
											</Table.Cell>
										{/if}
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					{/if}
				</section>
			{/if}
		{/snippet}
	</Deferred>
</div>
