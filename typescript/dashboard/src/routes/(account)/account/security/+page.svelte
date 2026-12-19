<script lang="ts">
	import { page } from '$app/state';
	import { IconFingerprint, IconLink } from '@tabler/icons-svelte';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import {
		addPasskey,
		confirmTotp,
		deletePasskey,
		deleteTotp,
		linkUpstream,
		passkeyRegistrationOptions,
		passkeys,
		regenerateRecoveryCodes,
		renamePasskey,
		securityOverview,
		setPassword,
		startTotp,
		unlinkUpstream,
		upstreamIdentities
	} from '#lib/security.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/** How a link to an upstream account ended, as `proto/auth/edge/upstream.proto` names it. */
	const OUTCOMES = ['accepted', 'rejected', 'taken', 'cancelled', 'failed'] as const;

	const overview = $derived(await securityOverview());

	// This page's own instances, dropped when it unmounts: what they show once is gone when the member comes back.
	const totpStart = startTotp.for('page');
	const totpConfirm = confirmTotp.for('page');
	const regenerate = regenerateRecoveryCodes.for('page');
	const link = linkUpstream.for('page');

	/** The authenticator being enrolled; it stays while a wrong code is retried. */
	let enrolment = $state<{ uri: string; secret: string; qr: string } | null>(null);
	/** The recovery codes just made, shown once. */
	let recoveryCodes = $state<string[] | null>(null);
	$effect(() => {
		const started = totpStart.result;
		if (started) enrolment = started.totp;
	});
	$effect(() => {
		const confirmed = totpConfirm.result;
		if (!confirmed) return;
		enrolment = null;
		recoveryCodes = confirmed.recoveryCodes;
	});
	$effect(() => {
		const regenerated = regenerate.result;
		if (regenerated) recoveryCodes = regenerated.recoveryCodes;
	});

	// A new authenticator or recovery codes are shown on the page; only refusals toast.
	toastForm(() => totpStart, () => null);
	toastForm(() => totpConfirm, () => null);
	toastForm(() => link, () => null);

	// How linking an upstream account ended, once, as the provider sent the browser back.
	onMount(() => {
		switch (OUTCOMES.find((outcome) => outcome === page.url.searchParams.get('upstream'))) {
			case undefined:
				return;
			case 'accepted':
				toast.success(m.security_upstream_accepted());
				return;
			case 'rejected':
				toast.error(m.security_upstream_rejected());
				return;
			case 'taken':
				toast.error(m.upstream_taken());
				return;
			case 'cancelled':
				toast.error(m.upstream_cancelled());
				return;
			default:
				toast.error(m.upstream_failed());
		}
	});

	/** `date` for the reader, or that it never happened. */
	function whenText(date: Date | null): string {
		return date ? formatDate(date) : m.security_never();
	}
</script>

{#snippet rows(count: number)}
	<div class="flex flex-col gap-2.5">
		{#each { length: count }, row (row)}
			<Skeleton class="h-16 w-full" />
		{/each}
	</div>
{/snippet}

<div class="flex flex-col gap-8">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{m.security_title()}</h1>
		<p class="text-muted-foreground">{m.security_description()}</p>
	</div>

	{#if recoveryCodes !== null}
		<Alert.Root>
			<Alert.Title>{m.security_recovery_codes()}</Alert.Title>
			<Alert.Description class="flex flex-col gap-3">
				<p>{m.security_recovery_codes_once()}</p>
				<pre class="font-mono text-sm">{recoveryCodes.join('\n')}</pre>
				<CopyButton value={recoveryCodes.join('\n')} />
			</Alert.Description>
		</Alert.Root>
	{/if}

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.security_passkeys()}</h2></Card.Title>
			<Card.Description>{m.security_passkeys_description()}</Card.Description>
		</Card.Header>
		<Card.Content>
			<Deferred value={passkeys()}>
				{#snippet skeleton()}{@render rows(2)}{/snippet}
				{#snippet children(passkeys)}
					{#if passkeys.length === 0}
						<Empty.Root>
							<Empty.Header>
								<Empty.Media variant="icon"><IconFingerprint /></Empty.Media>
								<Empty.Title>{m.security_passkeys_none()}</Empty.Title>
							</Empty.Header>
						</Empty.Root>
					{:else}
						<Item.Group>
							{#each passkeys as passkey (passkey.id)}
								{@const rename = renamePasskey.for(passkey.id)}
								<Item.Root variant="outline" size="sm">
									<Item.Media variant="icon"><IconFingerprint /></Item.Media>
									<Item.Content>
										<Item.Title>
											{passkey.name}
											{#if passkey.synced}<Badge variant="secondary">{m.security_passkey_synced()}</Badge>{/if}
										</Item.Title>
										<Item.Description>
											{m.security_passkey_meta({ created: whenText(passkey.createdAt), lastUsed: whenText(passkey.lastUsedAt) })}
										</Item.Description>
									</Item.Content>
									<Item.Actions>
										<FormDialog
											form={rename}
											label={m.security_passkey_rename()}
											title={m.security_passkey_rename_title({ name: passkey.name })}
											submit={m.save()}
											success={() => m.security_passkey_renamed()}
										>
											<Field.Field>
												<Field.FieldLabel for="passkey-name-{passkey.id}">
													{m.security_passkey_name()}
												</Field.FieldLabel>
												<Input id="passkey-name-{passkey.id}" {...rename.fields.name.as('text', passkey.name)} required />
											</Field.Field>
										</FormDialog>
										<ConfirmForm
											form={deletePasskey.for(passkey.id)}
											label={m.security_passkey_remove()}
											title={m.security_passkey_remove_title({ name: passkey.name })}
											description={m.security_passkey_remove_description()}
											success={() => m.security_passkey_removed()}
										/>
									</Item.Actions>
								</Item.Root>
							{/each}
						</Item.Group>
					{/if}
				{/snippet}
			</Deferred>
		</Card.Content>
		<Card.Footer>
			<div class="w-full sm:w-auto">
				<PasskeyButton
					mode="enrol"
					label={m.security_passkey_add()}
					begin={passkeyRegistrationOptions}
					finish={addPasskey}
					onerror={(message) => {
						if (message !== null) toast.error(message);
					}}
					ondone={() => toast.success(m.security_passkey_added())}
				/>
			</div>
		</Card.Footer>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.security_password()}</h2></Card.Title>
			<Card.Description>
				{overview.passwordChangedAt
					? m.security_password_set_at({ date: formatDate(overview.passwordChangedAt) })
					: m.security_password_none()}
			</Card.Description>
		</Card.Header>
		<Card.Footer>
			<FormDialog
				form={setPassword}
				label={overview.passwordChangedAt ? m.security_password_change() : m.security_password_create()}
				title={m.security_password()}
				description={m.security_password_description()}
				submit={m.save()}
				success={(result) => m.security_password_saved({ count: result.sessionsEnded ?? 0 })}
			>
				<Field.Field>
					<Field.FieldLabel for="password">{m.security_password_new()}</Field.FieldLabel>
					<Input id="password" {...setPassword.fields._password.as('password')} autocomplete="new-password" required />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="confirm">{m.security_password_confirm()}</Field.FieldLabel>
					<Input id="confirm" {...setPassword.fields._confirm.as('password')} autocomplete="new-password" required />
				</Field.Field>
			</FormDialog>
		</Card.Footer>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.security_two_factor()}</h2></Card.Title>
			<Card.Description>{m.security_two_factor_description()}</Card.Description>
		</Card.Header>
		<Card.Content class="flex flex-col gap-6">
			<div class="flex flex-wrap items-center gap-3">
				<div class="flex flex-col gap-1">
					<h3 class="font-medium">{m.security_totp()}</h3>
					<p class="text-sm text-muted-foreground">
						{#if overview.totp}
							{m.security_totp_enrolled({ date: formatDate(overview.totp.enrolledAt) })}
							{#if overview.totp.lastUsedAt}
								{m.security_totp_last_used({ date: formatDate(overview.totp.lastUsedAt) })}
							{/if}
						{:else}
							{m.security_totp_none()}
						{/if}
					</p>
				</div>
				<div class="ms-auto flex gap-2">
					<form {...totpStart.enhance(keepValues)}>
						<Button type="submit" variant="outline" size="sm">
							{overview.totp ? m.security_totp_replace() : m.security_totp_add()}
						</Button>
					</form>
					{#if overview.totp}
						<ConfirmForm
							form={deleteTotp}
							label={m.security_totp_remove()}
							title={m.security_totp_remove_title()}
							description={m.security_totp_remove_description()}
							success={() => m.security_totp_removed()}
						/>
					{/if}
				</div>
			</div>

			{#if enrolment !== null}
				<div class="flex flex-col gap-4 rounded-lg border p-4">
					<p class="text-sm">{m.security_totp_scan()}</p>
					<!-- Inline SVG rendered on the server from app-server's URI: the CSP blocks `data:` images. -->
					<div class="size-48 [&>svg]:size-full">{@html enrolment.qr}</div>
					<Field.Field>
						<Field.FieldLabel for="totp-secret">{m.security_totp_secret()}</Field.FieldLabel>
						<div class="flex w-full gap-2">
							<Input id="totp-secret" value={enrolment.secret} readonly class="font-mono" />
							<CopyButton value={enrolment.secret} />
						</div>
					</Field.Field>
					<form {...totpConfirm}>
						<Field.FieldGroup>
							<Field.Field>
								<Field.FieldLabel for="totp-code">{m.security_totp_code()}</Field.FieldLabel>
								<Input
									id="totp-code"
									{...totpConfirm.fields.code.as('text')}
									autocomplete="one-time-code"
									inputmode="numeric"
									required
								/>
							</Field.Field>
							<Button type="submit" class="self-start">{m.security_totp_confirm()}</Button>
						</Field.FieldGroup>
					</form>
				</div>
			{/if}

			<div class="flex flex-wrap items-center gap-3">
				<div class="flex flex-col gap-1">
					<h3 class="font-medium">{m.security_recovery()}</h3>
					<p class="text-sm text-muted-foreground">
						{m.security_recovery_left({ count: overview.recoveryCodesLeft })}
					</p>
				</div>
				<div class="ms-auto">
					<ConfirmForm
						form={regenerate}
						label={m.security_recovery_regenerate()}
						title={m.security_recovery_regenerate_title()}
						description={m.security_recovery_regenerate_description()}
						variant="outline"
					/>
				</div>
			</div>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.security_upstream()}</h2></Card.Title>
			<Card.Description>{m.security_upstream_description()}</Card.Description>
		</Card.Header>
		<Deferred value={upstreamIdentities()}>
			{#snippet skeleton()}
				<Card.Content>{@render rows(1)}</Card.Content>
			{/snippet}
			{#snippet children(identities)}
				{@const unlinked = overview.providers.filter(
					({ id }) => !identities.some(({ providerId }) => providerId === id)
				)}
				<Card.Content>
					{#if identities.length === 0}
						<Empty.Root>
							<Empty.Header>
								<Empty.Media variant="icon"><IconLink /></Empty.Media>
								<Empty.Title>{m.security_upstream_none()}</Empty.Title>
							</Empty.Header>
						</Empty.Root>
					{:else}
						<Item.Group>
							{#each identities as identity (identity.id)}
								<Item.Root variant="outline" size="sm">
									<Item.Media variant="icon"><IconLink /></Item.Media>
									<Item.Content>
										<Item.Title>{identity.providerName}</Item.Title>
										{#if identity.label !== null}
											<Item.Description>{identity.label}</Item.Description>
										{/if}
										<Item.Description>
											{m.security_upstream_meta({
												linked: whenText(identity.createdAt),
												lastUsed: whenText(identity.lastUsedAt)
											})}
										</Item.Description>
									</Item.Content>
									<Item.Actions>
										<ConfirmForm
											form={unlinkUpstream.for(identity.id)}
											label={m.security_upstream_unlink()}
											title={m.security_upstream_unlink_title({ provider: identity.providerName })}
											description={m.security_upstream_unlink_description()}
											success={() => m.security_upstream_unlinked()}
										/>
									</Item.Actions>
								</Item.Root>
							{/each}
						</Item.Group>
					{/if}
				</Card.Content>
				{#if unlinked.length > 0}
					<Card.Footer>
						<!-- The form redirects to the provider. -->
						<form {...link.enhance(keepValues)} class="flex flex-wrap gap-2">
							{#each unlinked as provider (provider.id)}
								<Button {...link.fields.provider.as('submit', provider.id)} variant="outline">
									{m.security_upstream_link({ provider: provider.displayName })}
								</Button>
							{/each}
						</form>
					</Card.Footer>
				{/if}
			{/snippet}
		</Deferred>
	</Card.Root>
</div>
