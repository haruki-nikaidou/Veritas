<script lang="ts" module>
	import type { RemoteFormField } from '$app/server';
	import type {
		ApplicationFormInput,
		ApplicationFormValues,
		ProtocolName,
		SamlFormValues
	} from '#lib/applications.js';

	type Fields = { [K in keyof ApplicationFormInput]-?: RemoteFormField<ApplicationFormInput[K]> };

	/** Replace what the SAML text fields hold with `saml`, read from SP metadata. */
	export function fillSaml(fields: Fields, saml: SamlFormValues) {
		fields.entity_id.set(saml.entityId);
		fields.acs_urls.set(saml.acsUrls.join('\n'));
		fields.attributes.set(saml.attributes.join('\n'));
		fields.sp_certificate.set(saml.spCertificate);
		fields.slo_url.set(saml.sloUrl);
	}
</script>

<script lang="ts">
	import { Checkbox, FormGroup, FormHelperText, Stack, Tag, TextArea, TextInput } from 'carbon-components-svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of an application's form, bound through `fields` of its
	 * remote form (`applicationForm` reads them). Without `application` it is
	 * a new one's, whose protocol and client type are picked here; an
	 * existing one's never change. `imported` are SAML settings read from SP
	 * metadata, shown instead of the stored ones; {@link fillSaml} puts them
	 * in the fields already edited.
	 */
	let {
		fields,
		application,
		disabled = false,
		imported = null
	}: {
		fields: Fields;
		application?: ApplicationFormValues | undefined;
		disabled?: boolean;
		imported?: SamlFormValues | null;
	} = $props();

	/** The protocol a new application is created with; imported SP metadata is for a SAML one. */
	let chosen = $derived<ProtocolName>(imported === null ? 'oidc' : 'saml');
	const protocol = $derived(application?.protocol ?? chosen);

	/** The client type a new OIDC application is created with. */
	let clientType = $state<'confidential' | 'public'>('confidential');
	/** Only a confidential client may be exempt from PKCE. */
	const confidential = $derived(
		application === undefined ? clientType === 'confidential' : application.clientType !== 'public'
	);

	/** The SAML settings shown: imported ones first. */
	const saml = $derived(imported ?? application?.saml ?? null);

	const PROTOCOL_LABELS = {
		oidc: m.application_protocol_oidc,
		proxy: m.application_protocol_proxy,
		saml: m.application_protocol_saml
	};

	/** The scopes besides `openid`, which is always allowed. */
	const SCOPES = ['profile', 'email', 'groups', 'roles', 'offline_access'] as const;

	/** A lifetime field's value: empty for the default. */
	const lifetime = (secs: number | undefined) => (secs ? String(secs) : '');
</script>

{#if application === undefined}
	<FormSelect
		id="application-protocol"
		name={fields.protocol.as('text').name}
		labelText={m.application_protocol()}
		helperText={m.application_protocol_hint()}
		bind:value={chosen}
		items={[
			{ value: 'oidc', label: m.application_protocol_oidc() },
			{ value: 'proxy', label: m.application_protocol_proxy() },
			{ value: 'saml', label: m.application_protocol_saml() }
		]}
	/>
{:else}
	<input {...fields.protocol.as('hidden', application.protocol)} />
	<div class="fixed-field">
		<span class="fixed-label">{m.application_protocol()}</span>
		<div id="application-protocol">
			<Tag size="sm" type="cool-gray">{PROTOCOL_LABELS[application.protocol]()}</Tag>
		</div>
	</div>
{/if}
<TextInput
	id="application-name"
	labelText={m.application_name()}
	{...fields.name.as('text', application?.name ?? '')}
	required
	{disabled}
/>
<TextInput
	id="application-launch-url"
	labelText={m.application_launch_url()}
	helperText={m.application_launch_url_hint()}
	{...fields.launch_url.as('url', application?.launchUrl ?? '')}
	{disabled}
/>
<TextInput
	id="application-icon-url"
	labelText={m.application_icon_url()}
	{...fields.icon_url.as('url', application?.iconUrl ?? '')}
	{disabled}
/>
{#if protocol === 'proxy'}
	<TextArea
		id="application-hosts"
		labelText={m.application_hosts()}
		helperText={m.application_hosts_hint()}
		{...fields.hosts.as('text', application?.hosts.join('\n') ?? '')}
		placeholder="app.example.com"
		required
		{disabled}
	/>
{:else if protocol === 'saml'}
	<TextInput
		id="application-entity-id"
		labelText={m.application_saml_entity_id()}
		helperText={m.application_saml_entity_id_hint()}
		{...fields.entity_id.as('text', saml?.entityId ?? '')}
		placeholder="https://sp.example.com/metadata"
		required
		{disabled}
	/>
	<TextArea
		id="application-acs-urls"
		labelText={m.application_saml_acs_urls()}
		helperText={m.application_saml_acs_urls_hint()}
		{...fields.acs_urls.as('text', saml?.acsUrls.join('\n') ?? '')}
		placeholder="https://sp.example.com/acs"
		required
		{disabled}
	/>
	<FormSelect
		id="application-name-id-format"
		name={fields.name_id_format.as('text').name}
		labelText={m.application_saml_name_id_format()}
		value={saml?.nameIdFormat ?? 'persistent'}
		{disabled}
		items={[
			{ value: 'persistent', label: m.application_saml_name_id_persistent() },
			{ value: 'email_address', label: m.application_saml_name_id_email() },
			{ value: 'transient', label: m.application_saml_name_id_transient() }
		]}
	/>
	<TextArea
		id="application-attributes"
		labelText={m.application_saml_attributes()}
		helperText={m.application_saml_attributes_hint()}
		{...fields.attributes.as('text', saml?.attributes.join('\n') ?? '')}
		placeholder="urn:oid:0.9.2342.19200300.100.1.3 email uri"
		{disabled}
	/>
	<div class="mono">
		<TextArea
			id="application-sp-certificate"
			labelText={m.application_saml_sp_certificate()}
			helperText={m.application_saml_sp_certificate_hint()}
			{...fields.sp_certificate.as('text', saml?.spCertificate ?? '')}
			placeholder="-----BEGIN CERTIFICATE-----"
			{disabled}
		/>
	</div>
	<TextInput
		id="application-slo-url"
		labelText={m.application_saml_slo_url()}
		helperText={m.application_saml_slo_url_hint()}
		{...fields.slo_url.as('url', saml?.sloUrl ?? '')}
		placeholder="https://sp.example.com/slo"
		{disabled}
	/>
	<FormSelect
		id="application-slo-binding"
		name={fields.slo_binding.as('text').name}
		labelText={m.application_saml_slo_binding()}
		value={saml?.sloBinding ?? 'redirect'}
		{disabled}
		items={[
			{ value: 'redirect', label: m.application_saml_slo_binding_redirect() },
			{ value: 'post', label: m.application_saml_slo_binding_post() }
		]}
	/>
{:else}
	{#if application === undefined}
		<FormSelect
			id="application-client-type"
			name={fields.client_type.as('text').name}
			labelText={m.application_client_type()}
			helperText={m.application_client_type_hint()}
			bind:value={clientType}
			items={[
				{ value: 'confidential', label: m.application_client_confidential() },
				{ value: 'public', label: m.application_client_public() }
			]}
		/>
	{:else}
		<div class="fixed-field">
			<span class="fixed-label">{m.application_client_type()}</span>
			<div id="application-client-type">
				<Tag size="sm" type="cool-gray">
					{application.clientType === 'public' ? m.application_client_public() : m.application_client_confidential()}
				</Tag>
			</div>
		</div>
	{/if}
	{#if confidential}
		<Checkbox
			id="application-require-pkce"
			name={fields.require_pkce.as('checkbox').name}
			labelText={m.application_require_pkce()}
			helperText={m.application_require_pkce_hint()}
			checked={application?.requirePkce ?? true}
			{disabled}
		/>
	{:else}
		<input {...fields.require_pkce.as('hidden', true)} />
	{/if}
	<TextArea
		id="application-redirect-uris"
		labelText={m.application_redirect_uris()}
		helperText={m.application_redirect_uris_hint()}
		{...fields.redirect_uris.as('text', application?.redirectUris.join('\n') ?? '')}
		required
		{disabled}
	/>
	<TextArea
		id="application-post-logout-redirect-uris"
		labelText={m.application_post_logout_redirect_uris()}
		helperText={m.application_uris_one_per_line()}
		{...fields.post_logout_redirect_uris.as('text', application?.postLogoutRedirectUris.join('\n') ?? '')}
		{disabled}
	/>
	<TextInput
		id="application-backchannel-logout-uri"
		labelText={m.application_backchannel_logout_uri()}
		helperText={m.application_backchannel_logout_uri_hint()}
		{...fields.backchannel_logout_uri.as('url', application?.backchannelLogoutUri ?? '')}
		{disabled}
	/>
	<FormGroup legendText={m.application_scopes()} noMargin>
		<Stack gap={3}>
			<FormHelperText>{m.application_scopes_hint()}</FormHelperText>
			<div>
				{#each SCOPES as scope (scope)}
					<Checkbox
						id="application-scope-{scope}"
						name={fields.scopes.as('checkbox', scope).name}
						value={scope}
						checked={application === undefined
							? scope === 'profile' || scope === 'email'
							: application.allowedScopes.includes(scope)}
						{disabled}
					>
						<svelte:fragment slot="labelChildren"><code>{scope}</code></svelte:fragment>
					</Checkbox>
				{/each}
			</div>
		</Stack>
	</FormGroup>
	<FormGroup legendText={m.application_claims()} noMargin>
		<Stack gap={6}>
			<TextInput
				id="application-groups-claim"
				labelText={m.application_groups_claim()}
				{...fields.groups_claim.as('text', application?.groupsClaim ?? '')}
				placeholder="groups"
				{disabled}
			/>
			<TextInput
				id="application-roles-claim"
				labelText={m.application_roles_claim()}
				{...fields.roles_claim.as('text', application?.rolesClaim ?? '')}
				placeholder="roles"
				{disabled}
			/>
			<TextArea
				id="application-group-filter"
				labelText={m.application_group_filter()}
				helperText={m.application_group_filter_hint()}
				{...fields.group_filter.as('text', application?.groupFilter.join('\n') ?? '')}
				{disabled}
			/>
			<Checkbox
				id="application-profile-in-id-token"
				name={fields.profile_in_id_token.as('checkbox').name}
				labelText={m.application_profile_in_id_token()}
				checked={application?.profileInIdToken ?? false}
				{disabled}
			/>
		</Stack>
	</FormGroup>
	<FormSelect
		id="application-consent-policy"
		name={fields.consent_policy.as('text').name}
		labelText={m.application_consent_policy()}
		value={application?.consentPolicy ?? 'explicit'}
		{disabled}
		items={[
			{ value: 'explicit', label: m.application_consent_explicit() },
			{ value: 'first_party', label: m.application_consent_first_party() }
		]}
	/>
	<FormGroup legendText={m.application_lifetimes()} noMargin>
		<Stack gap={3}>
			<FormHelperText>{m.application_lifetimes_hint()}</FormHelperText>
			<div class="lifetimes">
				<TextInput
					id="application-access-token"
					labelText={m.application_access_token_lifetime()}
					{...fields.access_token_lifetime_secs.as('text', lifetime(application?.accessTokenLifetimeSecs))}
					type="number"
					min="60"
					step="1"
					{disabled}
				/>
				<TextInput
					id="application-id-token"
					labelText={m.application_id_token_lifetime()}
					{...fields.id_token_lifetime_secs.as('text', lifetime(application?.idTokenLifetimeSecs))}
					type="number"
					min="60"
					step="1"
					{disabled}
				/>
				<TextInput
					id="application-refresh-token"
					labelText={m.application_refresh_token_lifetime()}
					{...fields.refresh_token_lifetime_secs.as('text', lifetime(application?.refreshTokenLifetimeSecs))}
					type="number"
					min="60"
					step="1"
					{disabled}
				/>
			</div>
		</Stack>
	</FormGroup>
	<Checkbox
		id="application-jwt-access-tokens"
		name={fields.jwt_access_tokens.as('checkbox').name}
		labelText={m.application_jwt_access_tokens()}
		helperText={m.application_jwt_access_tokens_hint()}
		checked={application?.jwtAccessTokens ?? false}
		{disabled}
	/>
{/if}

<style>
	/* A fixed setting shown like a field: a label over its value. */
	.fixed-field {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-03);
	}

	.fixed-label {
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		letter-spacing: var(--cds-label-01-letter-spacing);
		line-height: var(--cds-label-01-line-height);
	}

	code,
	.mono :global(textarea) {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.lifetimes {
		display: grid;
		gap: var(--cds-spacing-05);
		grid-template-columns: minmax(0, 1fr);
	}

	@media (min-width: 42rem) {
		.lifetimes {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}
</style>
