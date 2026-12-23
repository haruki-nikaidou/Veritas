<script lang="ts">
	import {
		Button,
		ContainedList,
		ContainedListItem,
		EmptyState,
		FormHelperText,
		Heading,
		Section,
		Stack,
		Tag,
		Text,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Email from 'carbon-icons-svelte/lib/Email.svelte';
	import {
		account,
		addAddress,
		changeUsername,
		notifyAllAddresses,
		removeAddress,
		requestVerification,
		saveProfile,
		setNotificationAddress,
		setPrimaryAddress,
		verifyCode
	} from '#lib/account.remote.js';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import MemberAvatar from '#lib/components/member-avatar.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const data = $derived(await account());

	toastForm(() => saveProfile, () => m.account_profile_saved());
	toastForm(() => changeUsername, () => m.account_username_saved());
	toastForm(
		() => requestVerification,
		(result) => {
			const address = data.addresses.find(({ id }) => id === result.requested)?.address ?? '';
			return result.expiresAt
				? m.account_address_code_sent({ address, date: formatDate(result.expiresAt) })
				: m.account_address_code_sent_now({ address });
		}
	);
	/** The languages the member may pick; a locale set elsewhere stays listed. */
	const locales = $derived([
		{ value: 'en', label: m.account_locale_en() },
		{ value: 'ja', label: m.account_locale_ja() },
		...(data.profile.locale === '' || ['en', 'ja'].includes(data.profile.locale)
			? []
			: [{ value: data.profile.locale, label: data.profile.locale }])
	]);
	/** The picture URL being typed, previewed before it is saved; `null` until the member edits it. */
	let avatarDraft = $state<string | null>(null);
	const avatarPreview = $derived((avatarDraft ?? data.profile.avatarUrl).trim() || null);
	/** The latest birthday app-server accepts: today, in UTC. */
	const today = new Date().toISOString().slice(0, 10);
</script>

<PageTitle parts={[m.account_title()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.account_title()}</Heading>

	<div class="tiles">
		<Tile>
			<Section level={2}>
				<Stack gap={6}>
					<Stack gap={3}>
						<Heading type="heading-03">{m.account_profile()}</Heading>
						<Text color="secondary">{m.account_profile_description()}</Text>
					</Stack>
					<form {...saveProfile.enhance(keepValues)}>
						<Stack gap={6}>
							<TextInput
								id="display_name"
								labelText={m.member_display_name()}
								{...saveProfile.fields.display_name.as('text', data.profile.displayName)}
								autocomplete="name"
								required
							/>
							<FormSelect
								id="locale"
								labelText={m.account_locale()}
								helperText={m.account_locale_hint()}
								name={saveProfile.fields.locale.as('text').name}
								value={data.profile.locale}
								items={[{ value: '', label: m.account_locale_default() }, ...locales]}
							/>
							<div class="avatar">
								<MemberAvatar
									src={avatarPreview}
									name={data.profile.displayName || data.profile.username}
									size="lg"
								/>
								<div class="grow">
									<TextInput
										id="avatar_url"
										labelText={m.member_avatar_url()}
										helperText={m.account_avatar_url_hint()}
										{...saveProfile.fields.avatar_url.as('url', data.profile.avatarUrl)}
										autocomplete="photo"
										placeholder="https://"
										oninput={(event) => (avatarDraft = event.currentTarget.value)}
									/>
								</div>
							</div>
							<div>
								<DatePicker
									id="birthday"
									labelText={m.member_birthday()}
									name={saveProfile.fields.birthday.as('text').name}
									min="1900-01-01"
									max={today}
									value={data.profile.birthday}
								/>
								<FormHelperText>{m.account_birthday_hint()}</FormHelperText>
							</div>
							<div>
								<Button type="submit">{m.save()}</Button>
							</div>
						</Stack>
					</form>
				</Stack>
			</Section>
		</Tile>

		<Tile>
			<Section level={2}>
				<Stack gap={6}>
					<Stack gap={3}>
						<Heading type="heading-03">{m.members_username()}</Heading>
						<Text color="secondary">{m.account_username_description()}</Text>
					</Stack>
					<form {...changeUsername.enhance(keepValues)}>
						<Stack gap={6}>
							<TextInput
								id="username"
								labelText={m.members_username()}
								{...changeUsername.fields.username.as('text', data.profile.username)}
								autocomplete="username"
								autocapitalize="none"
								spellcheck="false"
								required
							/>
							<div>
								<Button type="submit" kind="tertiary">{m.account_username_change()}</Button>
							</div>
						</Stack>
					</form>
				</Stack>
			</Section>
		</Tile>
	</div>

	<Section level={2}>
		<Stack gap={5}>
			<div class="header">
				<Stack gap={3}>
					<Heading type="heading-03">{m.account_addresses()}</Heading>
					<Text color="secondary">{m.account_addresses_description()}</Text>
				</Stack>
				<FormDialog
					form={addAddress}
					label={m.account_address_add()}
					title={m.account_address_add_title()}
					description={m.account_address_add_description()}
					submit={m.account_address_add()}
					success={() => m.account_address_added()}
					kind="primary"
					icon={Add}
				>
					<TextInput
						id="add-address"
						labelText={m.account_address()}
						{...addAddress.fields.address.as('email')}
						autocomplete="email"
						required
					/>
				</FormDialog>
			</div>

			{#if data.addresses.length === 0}
				<EmptyState size="sm" titleText={m.account_addresses_none()}>
					<svelte:fragment slot="illustration"><Email size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<ContainedList>
					{#each data.addresses as address (address.id)}
						{@const verify = verifyCode.for(address.id)}
						<ContainedListItem icon={Email}>
							<div class="item">
								<div class="info">
									<Stack gap={3}>
										<span class="title">{address.address}</span>
										<div class="row">
											{#if address.verified}
												<Tag size="sm" type="green">{m.account_address_verified()}</Tag>
											{:else}
												<Tag size="sm" type="outline">{m.member_address_unverified()}</Tag>
											{/if}
											{#if address.isPrimary}<Tag size="sm" type="blue">{m.member_address_primary()}</Tag>{/if}
											{#if address.isNotification}
												<Tag size="sm" type="cool-gray">{m.account_address_notices()}</Tag>
											{/if}
										</div>
									</Stack>
								</div>
								<div class="row">
									{#if !address.verified}
										<Button
											form="request-verification"
											{...requestVerification.fields.address_id.as('submit', address.id)}
											kind="tertiary"
											size="small"
											disabled={requestVerification.pending > 0}
										>
											{m.account_address_send_code()}
										</Button>
										<FormDialog
											form={verify}
											label={m.account_address_enter_code()}
											title={m.account_address_code_title({ address: address.address })}
											description={m.account_address_code_description()}
											submit={m.account_address_verify()}
											success={() => m.account_address_verified_done()}
										>
											<TextInput
												id="code-{address.id}"
												labelText={m.account_address_code()}
												{...verify.fields.code.as('text')}
												autocomplete="one-time-code"
												inputmode="numeric"
												required
											/>
										</FormDialog>
									{:else}
										{#if !address.isPrimary}
											<ConfirmForm
												form={setPrimaryAddress.for(address.id)}
												label={m.account_address_make_primary()}
												title={m.account_address_make_primary_title({ address: address.address })}
												description={m.account_address_make_primary_description()}
												kind="tertiary"
												success={() => m.account_address_primary_set()}
											/>
										{/if}
										{#if address.isNotification}
											<ConfirmForm
												form={notifyAllAddresses}
												label={m.account_address_notify_all()}
												title={m.account_address_notify_all_title()}
												description={m.account_address_notify_all_description()}
												kind="tertiary"
												success={() => m.account_address_notification_set()}
											/>
										{:else}
											<ConfirmForm
												form={setNotificationAddress.for(address.id)}
												label={m.account_address_notify()}
												title={m.account_address_notify_title({ address: address.address })}
												description={m.account_address_notify_description()}
												kind="tertiary"
												success={() => m.account_address_notification_set()}
											/>
										{/if}
									{/if}
									<ConfirmForm
										form={removeAddress.for(address.id)}
										label={m.account_address_remove()}
										title={m.account_address_remove_title({ address: address.address })}
										description={m.account_address_remove_description()}
										success={() => m.account_address_removed()}
									/>
								</div>
							</div>
						</ContainedListItem>
					{/each}
				</ContainedList>
			{/if}
			<form id="request-verification" {...requestVerification}></form>
		</Stack>
	</Section>
</Stack>

<style>
	.tiles {
		display: grid;
		gap: var(--cds-spacing-06);
		grid-template-columns: minmax(0, 1fr);
		align-items: start;
	}

	@media (min-width: 66rem) {
		.tiles {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	.avatar {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-05);
	}

	.grow {
		flex: 1;
		min-width: 0;
	}

	.header {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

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

	.title {
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-heading-compact-01-line-height);
		overflow-wrap: anywhere;
	}

	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}
</style>
