<script lang="ts">
	import { page } from '$app/state';
	import {
		Button,
		Callout,
		ContainedList,
		ContainedListItem,
		EmptyState,
		Heading,
		Layer,
		PasswordInput,
		Section,
		Stack,
		Tag,
		Text,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import FingerprintRecognition from 'carbon-icons-svelte/lib/FingerprintRecognition.svelte';
	import Link from 'carbon-icons-svelte/lib/Link.svelte';
	import { onMount } from 'svelte';
	import { toast } from 'ui-carbon/toast';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import CopyButton from '#lib/components/copy-button.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PasskeyButton from '#lib/components/passkey-button.svelte';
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

	// Both start from what a submission made before the page hydrated gave.
	/** The authenticator being enrolled; it stays while a wrong code is retried. */
	let enrolment = $state<{ uri: string; secret: string; qr: string } | null>(totpStart.result?.totp ?? null);
	/** The recovery codes just made, shown once. */
	let recoveryCodes = $state<string[] | null>(
		totpConfirm.result?.recoveryCodes ?? regenerate.result?.recoveryCodes ?? null
	);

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

<PageTitle parts={[m.security_title()]} />

<Stack gap={7}>
	<Stack gap={3}>
		<Heading type="heading-04">{m.security_title()}</Heading>
		<Text color="secondary">{m.security_description()}</Text>
	</Stack>

	{#if recoveryCodes !== null}
		<Callout kind="warning" lowContrast fullWidth titleText={m.security_recovery_codes()}>
			<Stack gap={4}>
				<p>{m.security_recovery_codes_once()}</p>
				<div class="codes">
					<pre>{recoveryCodes.join('\n')}</pre>
					<CopyButton value={recoveryCodes.join('\n')} />
				</div>
			</Stack>
		</Callout>
	{/if}

	<Tile>
		<Section level={2}>
			<Stack gap={6}>
				<Stack gap={3}>
					<Heading type="heading-03">{m.security_passkeys()}</Heading>
					<Text color="secondary">{m.security_passkeys_description()}</Text>
				</Stack>
				<Deferred value={passkeys()} rows={2}>
					{#snippet children(passkeys)}
						{#if passkeys.length === 0}
							<EmptyState size="sm" titleText={m.security_passkeys_none()}>
								<svelte:fragment slot="illustration"><FingerprintRecognition size={32} /></svelte:fragment>
							</EmptyState>
						{:else}
							<ContainedList>
								{#each passkeys as passkey (passkey.id)}
									{@const rename = renamePasskey.for(passkey.id)}
									<ContainedListItem icon={FingerprintRecognition}>
										<div class="item">
											<div class="info">
												<Stack gap={2}>
													<div class="heading">
														<span class="title">{passkey.name}</span>
														{#if passkey.synced}
															<Tag size="sm" type="cool-gray">{m.security_passkey_synced()}</Tag>
														{/if}
													</div>
													<Text type="body-compact-01" color="secondary">
														{m.security_passkey_meta({
															created: whenText(passkey.createdAt),
															lastUsed: whenText(passkey.lastUsedAt)
														})}
													</Text>
												</Stack>
											</div>
											<div class="actions">
												<FormDialog
													form={rename}
													label={m.security_passkey_rename()}
													title={m.security_passkey_rename_title({ name: passkey.name })}
													submit={m.save()}
													success={() => m.security_passkey_renamed()}
												>
													<TextInput
														id="passkey-name-{passkey.id}"
														labelText={m.security_passkey_name()}
														{...rename.fields.name.as('text', passkey.name)}
														required
													/>
												</FormDialog>
												<ConfirmForm
													form={deletePasskey.for(passkey.id)}
													label={m.security_passkey_remove()}
													title={m.security_passkey_remove_title({ name: passkey.name })}
													description={m.security_passkey_remove_description()}
													success={() => m.security_passkey_removed()}
												/>
											</div>
										</div>
									</ContainedListItem>
								{/each}
							</ContainedList>
						{/if}
					{/snippet}
				</Deferred>
				<div class="passkey">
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
			</Stack>
		</Section>
	</Tile>

	<Tile>
		<Section level={2}>
			<div class="item">
				<div class="info">
					<Stack gap={3}>
						<Heading type="heading-03">{m.security_password()}</Heading>
						<Text color="secondary">
							{overview.passwordChangedAt
								? m.security_password_set_at({ date: formatDate(overview.passwordChangedAt) })
								: m.security_password_none()}
						</Text>
					</Stack>
				</div>
				<FormDialog
					form={setPassword}
					label={overview.passwordChangedAt ? m.security_password_change() : m.security_password_create()}
					title={m.security_password()}
					description={m.security_password_description()}
					submit={m.save()}
					success={(result) => m.security_password_saved({ count: result.sessionsEnded ?? 0 })}
				>
					<PasswordInput
						id="password"
						labelText={m.security_password_new()}
						showPasswordLabel={m.password_show()}
						hidePasswordLabel={m.password_hide()}
						{...setPassword.fields._password.as('password')}
						autocomplete="new-password"
						required
					/>
					<PasswordInput
						id="confirm"
						labelText={m.security_password_confirm()}
						showPasswordLabel={m.password_show()}
						hidePasswordLabel={m.password_hide()}
						{...setPassword.fields._confirm.as('password')}
						autocomplete="new-password"
						required
					/>
				</FormDialog>
			</div>
		</Section>
	</Tile>

	<Tile>
		<Section level={2}>
			<Stack gap={6}>
				<Stack gap={3}>
					<Heading type="heading-03">{m.security_two_factor()}</Heading>
					<Text color="secondary">{m.security_two_factor_description()}</Text>
				</Stack>

				<Section level={3}>
					<Stack gap={5}>
						<div class="item">
							<div class="info">
								<Stack gap={2}>
									<Heading type="heading-compact-02">{m.security_totp()}</Heading>
									<Text type="body-compact-01" color="secondary">
										{#if overview.totp}
											{m.security_totp_enrolled({ date: formatDate(overview.totp.enrolledAt) })}
											{#if overview.totp.lastUsedAt}
												{m.security_totp_last_used({ date: formatDate(overview.totp.lastUsedAt) })}
											{/if}
										{:else}
											{m.security_totp_none()}
										{/if}
									</Text>
								</Stack>
							</div>
							<div class="actions">
								<form
									{...totpStart.enhance(async ({ submit }) => {
										if (await submit()) enrolment = totpStart.result?.totp ?? null;
									})}
								>
									<Button type="submit" kind="tertiary" size="small">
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
							<Layer>
								<Tile>
									<Stack gap={6}>
										<p>{m.security_totp_scan()}</p>
										<!-- Inline SVG rendered on the server from app-server's URI: the CSP blocks `data:` images. -->
										<div class="qr">{@html enrolment.qr}</div>
										<div class="secret">
											<div class="grow">
												<TextInput
													id="totp-secret"
													labelText={m.security_totp_secret()}
													value={enrolment.secret}
													readonly
												/>
											</div>
											<CopyButton value={enrolment.secret} />
										</div>
										<form
											{...totpConfirm.enhance(async ({ submit }) => {
												if (!(await submit())) return;
												enrolment = null;
												recoveryCodes = totpConfirm.result?.recoveryCodes ?? null;
											})}
										>
											<Stack gap={6}>
												<TextInput
													id="totp-code"
													labelText={m.security_totp_code()}
													{...totpConfirm.fields.code.as('text')}
													autocomplete="one-time-code"
													inputmode="numeric"
													required
												/>
												<div>
													<Button type="submit">{m.security_totp_confirm()}</Button>
												</div>
											</Stack>
										</form>
									</Stack>
								</Tile>
							</Layer>
						{/if}

						<div class="item">
							<div class="info">
								<Stack gap={2}>
									<Heading type="heading-compact-02">{m.security_recovery()}</Heading>
									<Text type="body-compact-01" color="secondary">
										{m.security_recovery_left({ count: overview.recoveryCodesLeft })}
									</Text>
								</Stack>
							</div>
							<ConfirmForm
								form={regenerate}
								onsuccess={(result) => (recoveryCodes = result.recoveryCodes)}
								label={m.security_recovery_regenerate()}
								title={m.security_recovery_regenerate_title()}
								description={m.security_recovery_regenerate_description()}
								kind="tertiary"
							/>
						</div>
					</Stack>
				</Section>
			</Stack>
		</Section>
	</Tile>

	<Tile>
		<Section level={2}>
			<Stack gap={6}>
				<Stack gap={3}>
					<Heading type="heading-03">{m.security_upstream()}</Heading>
					<Text color="secondary">{m.security_upstream_description()}</Text>
				</Stack>
				<Deferred value={upstreamIdentities()} rows={1}>
					{#snippet children(identities)}
						{@const unlinked = overview.providers.filter(
							({ id }) => !identities.some(({ providerId }) => providerId === id)
						)}
						<Stack gap={6}>
							{#if identities.length === 0}
								<EmptyState size="sm" titleText={m.security_upstream_none()}>
									<svelte:fragment slot="illustration"><Link size={32} /></svelte:fragment>
								</EmptyState>
							{:else}
								<ContainedList>
									{#each identities as identity (identity.id)}
										<ContainedListItem icon={Link}>
											<div class="item">
												<div class="info">
													<Stack gap={2}>
														<span class="title">{identity.providerName}</span>
														{#if identity.label !== null}
															<Text type="body-compact-01">{identity.label}</Text>
														{/if}
														<Text type="body-compact-01" color="secondary">
															{m.security_upstream_meta({
																linked: whenText(identity.createdAt),
																lastUsed: whenText(identity.lastUsedAt)
															})}
														</Text>
													</Stack>
												</div>
												<ConfirmForm
													form={unlinkUpstream.for(identity.id)}
													label={m.security_upstream_unlink()}
													title={m.security_upstream_unlink_title({ provider: identity.providerName })}
													description={m.security_upstream_unlink_description()}
													success={() => m.security_upstream_unlinked()}
												/>
											</div>
										</ContainedListItem>
									{/each}
								</ContainedList>
							{/if}
							{#if unlinked.length > 0}
								<!-- The form redirects to the provider. -->
								<form {...link.enhance(keepValues)} class="actions">
									{#each unlinked as provider (provider.id)}
										<Button {...link.fields.provider.as('submit', provider.id)} kind="tertiary" icon={Link}>
											{m.security_upstream_link({ provider: provider.displayName })}
										</Button>
									{/each}
								</form>
							{/if}
						</Stack>
					{/snippet}
				</Deferred>
			</Stack>
		</Section>
	</Tile>
</Stack>

<style>
	/* Carbon's item action slot fits one icon button: text buttons sit beside the text, below it when narrow. */
	.item {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-04);
	}

	.info {
		flex: 1 1 15rem;
		min-width: 0;
	}

	.actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}

	.heading {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.title {
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-heading-compact-01-line-height);
		overflow-wrap: anywhere;
	}

	.codes {
		display: flex;
		align-items: flex-start;
		gap: var(--cds-spacing-03);
	}

	pre {
		font-family: var(--cds-code-02-font-family);
		font-size: var(--cds-code-02-font-size);
		line-height: var(--cds-code-02-line-height);
	}

	.passkey {
		max-width: 20rem;
	}

	/*
	 * The QR code's modules are dark on light in both themes: not every
	 * authenticator app reads an inverted code. The padding is its quiet zone.
	 */
	.qr {
		--qr-light: var(--cds-background);
		--qr-dark: var(--cds-text-primary);
		width: 12rem;
		height: 12rem;
		padding: var(--cds-spacing-04);
		background: var(--qr-light);
	}

	:global(:root[theme='g100']) .qr {
		--qr-light: var(--cds-background-inverse);
		--qr-dark: var(--cds-text-inverse);
	}

	.qr :global(svg) {
		display: block;
		width: 100%;
		height: 100%;
	}

	.qr :global(rect) {
		fill: var(--qr-light);
	}

	.qr :global(path) {
		fill: var(--qr-dark);
	}

	.secret {
		display: flex;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}

	.grow {
		flex: 1;
		min-width: 0;
	}
</style>
