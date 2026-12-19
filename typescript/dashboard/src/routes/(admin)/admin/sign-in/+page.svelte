<script lang="ts">
	import { can } from '#lib/abilities.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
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

<div class="flex flex-col gap-6">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{m.admin_sign_in()}</h1>
		<p class="text-muted-foreground">{m.sign_in_settings_description()}</p>
	</div>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.sign_in_settings_policy()}</h2></Card.Title>
		</Card.Header>
		<Card.Content>
			<form {...updateSignInPolicy.enhance(keepValues)}>
				<Field.FieldGroup>
					<Field.FieldSet>
						<Field.FieldLegend variant="label">{m.sign_in_settings_methods()}</Field.FieldLegend>
						<Field.FieldDescription>{m.sign_in_settings_methods_hint()}</Field.FieldDescription>
						<Field.FieldGroup class="gap-3">
							{#each settings.methods as method (method)}
								<Field.Field orientation="horizontal">
									<Checkbox
										id="method-{method}"
										name={policy.methods.as('checkbox', method).name}
										value={method}
										checked={settings.policy.methods.includes(method)}
										disabled={!mayWrite}
									/>
									<Field.FieldLabel for="method-{method}">{methodLabel(method)}</Field.FieldLabel>
								</Field.Field>
							{/each}
						</Field.FieldGroup>
					</Field.FieldSet>

					<Field.Field orientation="horizontal">
						<Switch
							id="require-second-factor"
							name={policy.require_second_factor.as('checkbox').name}
							checked={settings.policy.requireSecondFactor}
							disabled={!mayWrite}
						/>
						<Field.FieldContent>
							<Field.FieldLabel for="require-second-factor">{m.sign_in_settings_require_second_factor()}</Field.FieldLabel>
							<Field.FieldDescription>{m.sign_in_settings_require_second_factor_hint()}</Field.FieldDescription>
						</Field.FieldContent>
					</Field.Field>

					<Field.FieldSet>
						<Field.FieldLegend variant="label">{m.sign_in_settings_second_factor_roles()}</Field.FieldLegend>
						<Field.FieldDescription>{m.sign_in_settings_second_factor_roles_hint()}</Field.FieldDescription>
						{#if settings.roles === null}
							{#each settings.policy.secondFactorRoleIds as roleId (roleId)}
								<input type="hidden" name={policy.second_factor_role_ids.as('checkbox', roleId).name} value={roleId} />
								<code class="text-xs">{roleId}</code>
							{:else}
								<p class="text-sm text-muted-foreground">{m.sign_in_settings_second_factor_roles_none()}</p>
							{/each}
						{:else}
							<Field.FieldGroup class="gap-3">
								{#each settings.roles as role (role.id)}
									<Field.Field orientation="horizontal">
										<Checkbox
											id="second-factor-role-{role.id}"
											name={policy.second_factor_role_ids.as('checkbox', role.id).name}
											value={role.id}
											checked={settings.policy.secondFactorRoleIds.includes(role.id)}
											disabled={!mayWrite}
										/>
										<Field.FieldLabel for="second-factor-role-{role.id}">{role.name}</Field.FieldLabel>
									</Field.Field>
								{/each}
							</Field.FieldGroup>
						{/if}
					</Field.FieldSet>

					<Field.Field orientation="horizontal">
						{#if data.abilities.root}
							<Switch
								id="permit-root"
								name={policy.permit_root_sign_in.as('checkbox').name}
								checked={settings.policy.permitRootSignIn}
							/>
						{:else}
							<!-- Only root may change it; a disabled switch posts nothing, so keep the current value. -->
							{#if settings.policy.permitRootSignIn}
								<input {...policy.permit_root_sign_in.as('hidden', true)} />
							{/if}
							<Switch id="permit-root" checked={settings.policy.permitRootSignIn} disabled />
						{/if}
						<Field.FieldContent>
							<Field.FieldLabel for="permit-root">{m.sign_in_settings_permit_root()}</Field.FieldLabel>
							<Field.FieldDescription>{m.sign_in_settings_permit_root_hint()}</Field.FieldDescription>
						</Field.FieldContent>
					</Field.Field>

					{#if mayWrite}
						<Button type="submit" class="self-start">{m.save()}</Button>
					{/if}
				</Field.FieldGroup>
			</form>
		</Card.Content>
	</Card.Root>

	<Card.Root>
		<Card.Header>
			<Card.Title><h2>{m.sign_in_settings_sessions()}</h2></Card.Title>
			<Card.Description>{m.sign_in_settings_sessions_hint()}</Card.Description>
		</Card.Header>
		<Card.Content>
			<form {...updateSessionLifetimes.enhance(keepValues)}>
				<Field.FieldGroup>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.FieldLabel for="idle-hours">{m.sign_in_settings_idle_hours()}</Field.FieldLabel>
							<Input
								id="idle-hours"
								{...session.idle_hours.as('number', settings.session.idleHours)}
								min="1"
								step="1"
								required
								disabled={!mayWrite}
							/>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="absolute-hours">{m.sign_in_settings_absolute_hours()}</Field.FieldLabel>
							<Input
								id="absolute-hours"
								{...session.absolute_hours.as('number', settings.session.absoluteHours)}
								min="1"
								step="1"
								required
								disabled={!mayWrite}
							/>
						</Field.Field>
					</div>
					{#if mayWrite}
						<Button type="submit" class="self-start">{m.save()}</Button>
					{/if}
				</Field.FieldGroup>
			</form>
		</Card.Content>
	</Card.Root>
</div>
