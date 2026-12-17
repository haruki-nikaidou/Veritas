<script lang="ts">
	import { enhance } from '$app/forms';
	import { IconSparkles } from '@tabler/icons-svelte';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { formAction } from '#lib/form-action.js';
	import { formatPrice, microToUsdInput } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	type Provider = Awaited<typeof data.providers>[number];
	type Model = Provider['models'][number];

	toastResults(
		() => form,
		(result) => {
			switch (result.done) {
				case 'provider_created':
					return m.ai_provider_created();
				case 'provider_updated':
					return m.ai_provider_updated();
				case 'provider_deleted':
					return m.ai_provider_deleted();
				case 'model_created':
					return m.ai_model_created();
				case 'model_updated':
					return m.ai_model_updated();
				case 'model_deleted':
					return m.ai_model_deleted();
				case 'settings':
					return m.ai_settings_saved();
				case 'memory':
					return m.ai_memory_saved();
				case 'memory_deleted':
					return m.ai_memory_deleted();
			}
		}
	);

	const PRICES = [
		{ name: 'price_input', key: 'inputPrice', label: m.ai_model_price_input },
		{ name: 'price_output', key: 'outputPrice', label: m.ai_model_price_output },
		{ name: 'price_cached_input', key: 'cachedInputPrice', label: m.ai_model_price_cached_input },
		{ name: 'price_cache_write', key: 'cacheWritePrice', label: m.ai_model_price_cache_write }
	] as const;

	/** The models a run may default to: the enabled ones, and the current default whatever its state. */
	function modelChoices(providers: Provider[]): { value: string; label: string }[] {
		return [
			{ value: '', label: m.ai_settings_default_model_none() },
			...providers.flatMap((provider) =>
				provider.models
					.filter((model) => model.enabled || model.id === data.settings.defaultModelId)
					.map((model) => ({ value: model.id, label: `${model.displayName} (${provider.vendor})` }))
			)
		];
	}
</script>

{#snippet providerFields(id: string, provider?: Provider)}
	<Field.Field>
		<Field.FieldLabel for="{id}-base-url">{m.ai_provider_base_url()}</Field.FieldLabel>
		<Input id="{id}-base-url" name="base_url" type="url" placeholder="https://" value={provider?.baseUrl ?? ''} />
		<Field.FieldDescription>{m.ai_provider_base_url_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-api-key">{m.ai_provider_api_key()}</Field.FieldLabel>
		<Input id="{id}-api-key" name="api_key" type="password" autocomplete="off" required={provider === undefined} />
		{#if provider !== undefined}
			<Field.FieldDescription>{m.ai_provider_api_key_keep()}</Field.FieldDescription>
		{/if}
	</Field.Field>
{/snippet}

{#snippet modelFields(id: string, model?: Model)}
	{#if model === undefined}
		<Field.Field>
			<Field.FieldLabel for="{id}-model">{m.ai_model_id()}</Field.FieldLabel>
			<Input id="{id}-model" name="model" autocomplete="off" spellcheck="false" required />
			<Field.FieldDescription>{m.ai_model_id_hint()}</Field.FieldDescription>
		</Field.Field>
	{/if}
	<Field.Field>
		<Field.FieldLabel for="{id}-display-name">{m.ai_model_display_name()}</Field.FieldLabel>
		<Input id="{id}-display-name" name="display_name" value={model?.displayName ?? ''} required />
	</Field.Field>
	<Field.Set>
		<Field.Legend variant="label">{m.ai_model_prices()}</Field.Legend>
		<Field.Description>{m.ai_model_price_hint()}</Field.Description>
		<div class="grid gap-4 sm:grid-cols-2">
			{#each PRICES as price (price.name)}
				<Field.Field>
					<Field.FieldLabel for="{id}-{price.name}">{price.label()}</Field.FieldLabel>
					<Input
						id="{id}-{price.name}"
						name={price.name}
						inputmode="decimal"
						pattern={'\\d+(\\.\\d{1,6})?'}
						value={model === undefined ? '0' : microToUsdInput(BigInt(model[price.key]))}
						required
					/>
				</Field.Field>
			{/each}
		</div>
	</Field.Set>
	<Field.Field orientation="horizontal">
		<Switch id="{id}-enabled" name="enabled" checked={model?.enabled ?? true} />
		<Field.FieldContent>
			<Field.FieldLabel for="{id}-enabled">{m.ai_model_enabled()}</Field.FieldLabel>
			<Field.FieldDescription>{m.ai_model_enabled_hint()}</Field.FieldDescription>
		</Field.FieldContent>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-10">
	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h2 class="text-xl font-semibold">{m.ai_nav_providers()}</h2>
				<p class="text-sm text-muted-foreground">{m.ai_providers_description()}</p>
			</div>
			<div class="ms-auto">
				<FormDialog
					action="?/create_provider"
					label={m.ai_provider_create()}
					title={m.ai_provider_create()}
					submit={m.ai_provider_create_submit()}
					variant="default"
					size="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-provider-vendor">{m.ai_provider_vendor()}</Field.FieldLabel>
						<FormSelect
							id="create-provider-vendor"
							name="vendor"
							required
							items={data.vendors.map((vendor) => ({ value: vendor, label: vendor }))}
						/>
					</Field.Field>
					{@render providerFields('create-provider')}
				</FormDialog>
			</div>
		</div>

		<Deferred value={data.providers}>
			{#snippet children(providers)}
				{#if providers.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconSparkles /></Empty.Media>
							<Empty.Title>{m.ai_providers_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					{#each providers as provider (provider.id)}
						<Card.Root>
							<Card.Header>
								<Card.Title><h3>{provider.vendor}</h3></Card.Title>
								<Card.Description>
									{provider.baseUrl ?? m.ai_provider_default_url()}
									{#if provider.createdAt}
										· {m.ai_provider_created_on({ date: formatDate(provider.createdAt) })}
									{/if}
								</Card.Description>
								<Card.Action class="flex flex-wrap justify-end gap-2">
									<FormDialog
										action="?/create_model"
										label={m.ai_model_create()}
										title={m.ai_model_create_title({ provider: provider.vendor })}
										submit={m.ai_model_create_submit()}
										fields={{ provider_id: provider.id }}
									>
										{@render modelFields(`create-model-${provider.id}`)}
									</FormDialog>
									<FormDialog
										action="?/update_provider"
										label={m.upstream_edit()}
										title={m.ai_provider_edit_title({ provider: provider.vendor })}
										submit={m.save()}
										fields={{ id: provider.id }}
									>
										{@render providerFields(`edit-provider-${provider.id}`, provider)}
									</FormDialog>
									<ConfirmForm
										action="?/delete_provider"
										label={m.upstream_delete()}
										title={m.ai_provider_delete_title({ provider: provider.vendor })}
										description={m.ai_provider_delete_description()}
										fields={{ id: provider.id }}
									/>
								</Card.Action>
							</Card.Header>
							<Card.Content>
								{#if provider.models.length === 0}
									<p class="text-sm text-muted-foreground">{m.ai_model_none()}</p>
								{:else}
									<Table.Root>
										<Table.Header>
											<Table.Row>
												<Table.Head>{m.ai_model_display_name()}</Table.Head>
												<Table.Head>{m.ai_model_id()}</Table.Head>
												<Table.Head>{m.upstream_state()}</Table.Head>
												{#each PRICES as price (price.name)}
													<Table.Head class="text-end">{price.label()}</Table.Head>
												{/each}
												<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
											</Table.Row>
										</Table.Header>
										<Table.Body>
											{#each provider.models as model (model.id)}
												<Table.Row>
													<Table.Cell class="font-medium">{model.displayName}</Table.Cell>
													<Table.Cell><code class="text-xs">{model.model}</code></Table.Cell>
													<Table.Cell>
														{#if model.enabled}
															<Badge variant="secondary">{m.upstream_state_enabled()}</Badge>
														{:else}
															<Badge variant="outline">{m.upstream_state_disabled()}</Badge>
														{/if}
													</Table.Cell>
													{#each PRICES as price (price.name)}
														<Table.Cell class="text-end tabular-nums">
															{formatPrice(BigInt(model[price.key]))}
														</Table.Cell>
													{/each}
													<Table.Cell>
														<div class="flex justify-end gap-2">
															<FormDialog
																action="?/update_model"
																label={m.upstream_edit()}
																title={m.ai_model_edit_title({ model: model.displayName })}
																submit={m.save()}
																fields={{ id: model.id }}
															>
																{@render modelFields(`edit-model-${model.id}`, model)}
															</FormDialog>
															<ConfirmForm
																action="?/delete_model"
																label={m.upstream_delete()}
																title={m.ai_model_delete_title({ model: model.displayName })}
																description={m.ai_model_delete_description()}
																fields={{ id: model.id }}
															/>
														</div>
													</Table.Cell>
												</Table.Row>
											{/each}
										</Table.Body>
									</Table.Root>
									<p class="mt-2 text-xs text-muted-foreground">{m.ai_model_price_hint()}</p>
								{/if}
							</Card.Content>
						</Card.Root>
					{/each}
				{/if}
			{/snippet}
		</Deferred>
	</section>

	<section class="flex flex-col gap-4">
		<h2 class="text-xl font-semibold">{m.ai_settings_title()}</h2>
		<Deferred value={data.providers} rows={3}>
			{#snippet children(providers)}
				<form
					method="POST"
					action={formAction('settings')}
					use:enhance={() =>
						({ update }) =>
							update({ reset: false })}
				>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="settings-system-prompt">{m.ai_settings_system_prompt()}</Field.FieldLabel>
							<Textarea
								id="settings-system-prompt"
								name="system_prompt"
								rows={8}
								maxlength={16000}
								value={data.settings.systemPrompt}
							/>
							<Field.FieldDescription>{m.ai_settings_system_prompt_hint()}</Field.FieldDescription>
						</Field.Field>
						<Field.Field>
							<Field.FieldLabel for="settings-default-model">{m.ai_settings_default_model()}</Field.FieldLabel>
							<FormSelect
								id="settings-default-model"
								name="default_model_id"
								value={data.settings.defaultModelId ?? ''}
								items={modelChoices(providers)}
							/>
						</Field.Field>
						<div class="grid gap-4 sm:grid-cols-2">
							<Field.Field>
								<Field.FieldLabel for="settings-max-turns">{m.ai_settings_max_turns()}</Field.FieldLabel>
								<Input
									id="settings-max-turns"
									name="max_turns"
									type="number"
									min={1}
									max={32}
									value={data.settings.maxTurns}
									required
								/>
							</Field.Field>
							<Field.Field>
								<Field.FieldLabel for="settings-max-output-tokens">
									{m.ai_settings_max_output_tokens()}
								</Field.FieldLabel>
								<Input
									id="settings-max-output-tokens"
									name="max_output_tokens"
									type="number"
									min={256}
									max={32768}
									value={data.settings.maxOutputTokens}
									required
								/>
							</Field.Field>
						</div>
						<Button type="submit" class="self-start">{m.save()}</Button>
					</Field.FieldGroup>
				</form>
			{/snippet}
		</Deferred>
	</section>

	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h2 class="text-xl font-semibold">{m.ai_memory_title()}</h2>
				<p class="text-sm text-muted-foreground">{m.ai_memory_hint()}</p>
			</div>
			{#if data.memory.configured}
				<Badge variant="secondary">{m.ai_memory_on()}</Badge>
				<div class="ms-auto">
					<ConfirmForm
						action="?/delete_memory"
						label={m.ai_memory_delete()}
						title={m.ai_memory_delete_title()}
						description={m.ai_memory_delete_description()}
						size="default"
					/>
				</div>
			{:else}
				<Badge variant="outline">{m.ai_memory_off()}</Badge>
			{/if}
		</div>
		<form
			method="POST"
			action={formAction('memory')}
			use:enhance={() =>
				({ update }) =>
					update({ reset: false })}
		>
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="memory-base-url">{m.ai_memory_base_url()}</Field.FieldLabel>
					<Input
						id="memory-base-url"
						name="base_url"
						type="url"
						placeholder="https://"
						value={data.memory.baseUrl}
						required
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="memory-api-key">{m.ai_provider_api_key()}</Field.FieldLabel>
					<Input id="memory-api-key" name="api_key" type="password" autocomplete="off" />
					<Field.FieldDescription>
						{data.memory.hasApiKey ? m.ai_provider_api_key_keep() : m.ai_memory_api_key_hint()}
					</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="memory-bank-prefix">{m.ai_memory_bank_prefix()}</Field.FieldLabel>
					<Input
						id="memory-bank-prefix"
						name="bank_prefix"
						pattern={'[a-z0-9\\-]{1,32}'}
						autocapitalize="none"
						spellcheck="false"
						value={data.memory.bankPrefix || 'veritas'}
						required
					/>
					<Field.FieldDescription>{m.ai_memory_bank_prefix_hint()}</Field.FieldDescription>
				</Field.Field>
				<Button type="submit" class="self-start">{m.save()}</Button>
			</Field.FieldGroup>
		</form>
	</section>
</div>
