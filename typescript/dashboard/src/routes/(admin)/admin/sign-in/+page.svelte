<script lang="ts">
	import {
		Button,
		Checkbox,
		FormGroup,
		FormHelperText,
		Heading,
		Stack,
		TextInput,
		Tile,
		Toggle
	} from 'carbon-components-svelte';
	import { can } from '#lib/abilities.js';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { signInSettings, updateSessionLifetimes, updateSignInPolicy } from '#lib/sign-in-settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const settings = $derived(await signInSettings());
	const mayWrite = $derived(can(data.abilities, 'auth.settings.write'));
	const policy = updateSignInPolicy.fields;
	const session = updateSessionLifetimes.fields;

	toastForm(
		() => updateSignInPolicy,
		() => m.sign_in_settings_policy_saved()
	);
	toastForm(
		() => updateSessionLifetimes,
		() => m.sign_in_settings_sessions_saved()
	);

	function methodLabel(method: (typeof settings.methods)[number]): string {
		switch (method) {
			case 'password':
				return m.sign_in_settings_method_password();
			case 'totp':
				return m.sign_in_settings_method_totp();
			case 'recovery_code':
				return m.sign_in_settings_method_recovery_code();
			case 'passkey':
				return m.sign_in_settings_method_passkey();
			case 'email_code':
				return m.sign_in_settings_method_email_code();
			case 'magic_link':
				return m.sign_in_settings_method_magic_link();
			case 'upstream':
				return m.sign_in_settings_method_upstream();
		}
	}
</script>

<PageTitle parts={[m.admin_sign_in(), m.nav_admin()]} />

<Stack gap={7}>
	<Stack gap={3}>
		<Heading type="heading-04">{m.admin_sign_in()}</Heading>
		<p class="secondary">{m.sign_in_settings_description()}</p>
	</Stack>

	<Tile>
		<Stack gap={6}>
			<h2 class="section">{m.sign_in_settings_policy()}</h2>
			<form {...updateSignInPolicy.enhance(keepValues)}>
				<Stack gap={7}>
					<FormGroup legendText={m.sign_in_settings_methods()} noMargin>
						<Stack gap={3}>
							<FormHelperText>{m.sign_in_settings_methods_hint()}</FormHelperText>
							<div>
								{#each settings.methods as method (method)}
									<Checkbox
										id="method-{method}"
										name={policy.methods.as('checkbox', method).name}
										value={method}
										labelText={methodLabel(method)}
										checked={settings.policy.methods.includes(method)}
										disabled={!mayWrite}
									/>
								{/each}
							</div>
						</Stack>
					</FormGroup>

					<!-- No on/off text beside the switches: the label and hint say what each does. -->
					<Toggle
						id="require-second-factor"
						name={policy.require_second_factor.as('checkbox').name}
						toggled={settings.policy.requireSecondFactor}
						labelText={m.sign_in_settings_require_second_factor()}
						helperText={m.sign_in_settings_require_second_factor_hint()}
						labelA=""
						labelB=""
						disabled={!mayWrite}
					/>

					<FormGroup legendText={m.sign_in_settings_second_factor_roles()} noMargin>
						<Stack gap={3}>
							<FormHelperText>{m.sign_in_settings_second_factor_roles_hint()}</FormHelperText>
							{#if settings.roles === null}
								{#each settings.policy.secondFactorRoleIds as roleId (roleId)}
									<input
										type="hidden"
										name={policy.second_factor_role_ids.as('checkbox', roleId).name}
										value={roleId}
									/>
									<code>{roleId}</code>
								{:else}
									<p class="secondary">{m.sign_in_settings_second_factor_roles_none()}</p>
								{/each}
							{:else}
								<div>
									{#each settings.roles as role (role.id)}
										<Checkbox
											id="second-factor-role-{role.id}"
											name={policy.second_factor_role_ids.as('checkbox', role.id).name}
											value={role.id}
											labelText={role.name}
											checked={settings.policy.secondFactorRoleIds.includes(role.id)}
											disabled={!mayWrite}
										/>
									{/each}
								</div>
							{/if}
						</Stack>
					</FormGroup>

					{#if data.abilities.root}
						<Toggle
							id="permit-root"
							name={policy.permit_root_sign_in.as('checkbox').name}
							toggled={settings.policy.permitRootSignIn}
							labelText={m.sign_in_settings_permit_root()}
							helperText={m.sign_in_settings_permit_root_hint()}
							labelA=""
							labelB=""
						/>
					{:else}
						<!-- Only root may change it; a disabled switch posts nothing, so keep the current value. -->
						{#if settings.policy.permitRootSignIn}
							<input {...policy.permit_root_sign_in.as('hidden', true)} />
						{/if}
						<Toggle
							id="permit-root"
							toggled={settings.policy.permitRootSignIn}
							labelText={m.sign_in_settings_permit_root()}
							helperText={m.sign_in_settings_permit_root_hint()}
							labelA=""
							labelB=""
							disabled
						/>
					{/if}

					{#if mayWrite}
						<div><Button type="submit">{m.save()}</Button></div>
					{/if}
				</Stack>
			</form>
		</Stack>
	</Tile>

	<Tile>
		<Stack gap={6}>
			<Stack gap={3}>
				<h2 class="section">{m.sign_in_settings_sessions()}</h2>
				<p class="secondary">{m.sign_in_settings_sessions_hint()}</p>
			</Stack>
			<form {...updateSessionLifetimes.enhance(keepValues)}>
				<Stack gap={6}>
					<div class="hours">
						<TextInput
							id="idle-hours"
							labelText={m.sign_in_settings_idle_hours()}
							{...session.idle_hours.as('number', settings.session.idleHours)}
							min="1"
							step="1"
							required
							disabled={!mayWrite}
						/>
						<TextInput
							id="absolute-hours"
							labelText={m.sign_in_settings_absolute_hours()}
							{...session.absolute_hours.as('number', settings.session.absoluteHours)}
							min="1"
							step="1"
							required
							disabled={!mayWrite}
						/>
					</div>
					{#if mayWrite}
						<div><Button type="submit">{m.save()}</Button></div>
					{/if}
				</Stack>
			</form>
		</Stack>
	</Tile>
</Stack>

<style>
	.section {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.secondary {
		color: var(--cds-text-secondary);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.hours {
		display: grid;
		gap: var(--cds-spacing-05);
		grid-template-columns: minmax(0, 1fr);
	}

	@media (min-width: 42rem) {
		.hours {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}
</style>
