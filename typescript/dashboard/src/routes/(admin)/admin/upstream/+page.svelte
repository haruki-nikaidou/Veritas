<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { IconCloudLock } from '@tabler/icons-svelte';
	import { can } from '#lib/abilities.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import {
		createUpstreamProvider,
		deleteUpstreamProvider,
		updateUpstreamProvider,
		upstreamProviders,
		upstreamRedirectUri
	} from '#lib/upstream.remote.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const redirectUri = $derived(await upstreamRedirectUri());
	const mayWrite = $derived(can(data.abilities, 'auth.upstream_providers.write'));

	/** The fields a provider's forms share. */
	interface ProviderFields {
		display_name: RemoteFormField<string>;
		client_id: RemoteFormField<string>;
		_client_secret: RemoteFormField<string>;
		link_by_verified_email: RemoteFormField<boolean>;
		enabled: RemoteFormField<boolean>;
	}

	function kindLabel(kind: Awaited<ReturnType<typeof upstreamProviders>>[number]['kind']): string {
		switch (kind) {
			case 'oidc':
				return m.upstream_kind_oidc();
			case 'google':
				return 'Google';
			case 'github':
				return 'GitHub';
			case 'discord':
				return 'Discord';
			case null:
				return m.upstream_kind_unknown();
		}
	}
</script>

{#snippet commonFields(
	id: string,
	fields: ProviderFields,
	provider?: { displayName: string; clientId: string; linkByVerifiedEmail: boolean; enabled: boolean }
)}
	<Field.Field>
		<Field.FieldLabel for="{id}-display-name">{m.upstream_display_name()}</Field.FieldLabel>
		<Input id="{id}-display-name" {...fields.display_name.as('text', provider?.displayName ?? '')} required />
		<Field.FieldDescription>{m.upstream_display_name_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-client-id">{m.upstream_client_id()}</Field.FieldLabel>
		<Input id="{id}-client-id" {...fields.client_id.as('text', provider?.clientId ?? '')} autocomplete="off" required />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-client-secret">{m.upstream_client_secret()}</Field.FieldLabel>
		<Input
			id="{id}-client-secret"
			{...fields._client_secret.as('password')}
			autocomplete="off"
			required={provider === undefined}
		/>
		{#if provider !== undefined}
			<Field.FieldDescription>{m.upstream_client_secret_keep()}</Field.FieldDescription>
		{/if}
	</Field.Field>
	<Field.Field orientation="horizontal">
		<Checkbox
			id="{id}-link-by-email"
			name={fields.link_by_verified_email.as('checkbox').name}
			checked={provider?.linkByVerifiedEmail ?? false}
		/>
		<Field.FieldContent>
			<Field.FieldLabel for="{id}-link-by-email">{m.upstream_link_by_email()}</Field.FieldLabel>
			<Field.FieldDescription>{m.upstream_link_by_email_hint()}</Field.FieldDescription>
		</Field.FieldContent>
	</Field.Field>
	<Field.Field orientation="horizontal">
		<Switch id="{id}-enabled" name={fields.enabled.as('checkbox').name} checked={provider?.enabled ?? true} />
		<Field.FieldContent>
			<Field.FieldLabel for="{id}-enabled">{m.upstream_enabled()}</Field.FieldLabel>
			<Field.FieldDescription>{m.upstream_enabled_hint()}</Field.FieldDescription>
		</Field.FieldContent>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-6">
	<div class="flex flex-wrap items-center gap-3">
		<div class="flex flex-col gap-1">
			<h1 class="text-2xl font-semibold">{m.admin_upstream()}</h1>
			<p class="text-muted-foreground">{m.upstream_description()}</p>
		</div>
		{#if mayWrite}
			<div class="ms-auto">
				<FormDialog
					form={createUpstreamProvider}
					success={() => m.upstream_created()}
					label={m.upstream_create()}
					title={m.upstream_create()}
					submit={m.upstream_create_submit()}
					variant="default"
					size="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-kind">{m.upstream_kind()}</Field.FieldLabel>
						<FormSelect
							id="create-kind"
							name={createUpstreamProvider.fields.kind.as('text').name}
							value="oidc"
							items={[
								{ value: 'oidc', label: m.upstream_kind_oidc() },
								{ value: 'google', label: 'Google' },
								{ value: 'github', label: 'GitHub' },
								{ value: 'discord', label: 'Discord' }
							]}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="create-issuer">{m.upstream_issuer()}</Field.FieldLabel>
						<Input id="create-issuer" {...createUpstreamProvider.fields.issuer.as('url')} placeholder="https://" />
						<Field.FieldDescription>{m.upstream_issuer_hint()}</Field.FieldDescription>
					</Field.Field>
					{@render commonFields('create', createUpstreamProvider.fields)}
				</FormDialog>
			</div>
		{/if}
	</div>

	{#if redirectUri !== null}
		<Alert.Root>
			<Alert.Title>{m.upstream_redirect_uri()}</Alert.Title>
			<Alert.Description class="flex flex-col gap-3">
				<p>{m.upstream_redirect_uri_hint()}</p>
				<div class="flex w-full gap-2">
					<Input value={redirectUri} readonly aria-label={m.upstream_redirect_uri()} />
					<CopyButton value={redirectUri} />
				</div>
			</Alert.Description>
		</Alert.Root>
	{/if}

	<Deferred value={upstreamProviders()}>
		{#snippet children(providers)}
			{#if providers.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconCloudLock /></Empty.Media>
						<Empty.Title>{m.upstream_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.upstream_display_name()}</Table.Head>
							<Table.Head>{m.upstream_kind()}</Table.Head>
							<Table.Head>{m.upstream_client_id()}</Table.Head>
							<Table.Head>{m.upstream_state()}</Table.Head>
							<Table.Head>{m.created_at()}</Table.Head>
							{#if mayWrite}<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>{/if}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each providers as provider (provider.id)}
							{@const update = updateUpstreamProvider.for(provider.id)}
							<Table.Row>
								<Table.Cell class="font-medium">{provider.displayName}</Table.Cell>
								<Table.Cell>
									<div class="flex flex-col gap-1">
										<span>{kindLabel(provider.kind)}</span>
										{#if provider.issuer !== null}
											<span class="text-xs text-muted-foreground">{provider.issuer}</span>
										{/if}
									</div>
								</Table.Cell>
								<Table.Cell><code class="text-xs">{provider.clientId}</code></Table.Cell>
								<Table.Cell>
									<div class="flex flex-wrap gap-1">
										{#if provider.enabled}
											<Badge variant="secondary">{m.upstream_state_enabled()}</Badge>
										{:else}
											<Badge variant="outline">{m.upstream_state_disabled()}</Badge>
										{/if}
										{#if provider.linkByVerifiedEmail}
											<Badge variant="outline">{m.upstream_links_by_email()}</Badge>
										{/if}
									</div>
								</Table.Cell>
								<Table.Cell class="text-muted-foreground">
									{provider.createdAt ? formatDate(provider.createdAt) : ''}
								</Table.Cell>
								{#if mayWrite}
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<FormDialog
												form={update}
												label={m.upstream_edit()}
												title={m.upstream_edit_title({ provider: provider.displayName })}
												submit={m.save()}
												success={() => m.upstream_updated()}
											>
												{@render commonFields(`edit-${provider.id}`, update.fields, provider)}
											</FormDialog>
											<ConfirmForm
												form={deleteUpstreamProvider.for(provider.id)}
												label={m.upstream_delete()}
												title={m.upstream_delete_title({ provider: provider.displayName })}
												description={m.upstream_delete_description()}
												success={() => m.upstream_deleted()}
											/>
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
</div>
