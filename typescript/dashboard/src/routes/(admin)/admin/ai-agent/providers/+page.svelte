<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { IconSparkles } from '@tabler/icons-svelte';
	import { formatDate } from '#lib/admin.js';
	import {
		aiProviders,
		aiVendors,
		createModel,
		createProvider,
		deleteMemoryBackend,
		deleteModel,
		deleteProvider,
		memoryBackend,
		setMemoryBackend,
		updateModel,
		updateProvider
	} from '#lib/ai-agent.remote.js';
	import AiModelImport from '#lib/components/ai-model-import.svelte';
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
	import { formatPrice, microToUsdInput } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	type Provider = Awaited<ReturnType<typeof aiProviders>>[number];
	type Model = Provider['models'][number];

	/** The fields a provider's base URL and API key are entered in. */
	type ProviderFields = { base_url: RemoteFormField<string>; _api_key: RemoteFormField<string> };
	/** The fields a model's name, prices and state are entered in. */
	type ModelFields = {
		display_name: RemoteFormField<string>;
		price_input: RemoteFormField<string>;
		price_output: RemoteFormField<string>;
		price_cached_input: RemoteFormField<string>;
		price_cache_write: RemoteFormField<string>;
		enabled: RemoteFormField<boolean>;
	};

	const [vendors, memory] = $derived(await Promise.all([aiVendors(), memoryBackend()]));

	toastForm(
		() => setMemoryBackend,
		() => m.ai_memory_saved()
	);

	const PRICES = [
		{ name: 'price_input', key: 'inputPrice', label: m.ai_model_price_input },
		{ name: 'price_output', key: 'outputPrice', label: m.ai_model_price_output },
		{ name: 'price_cached_input', key: 'cachedInputPrice', label: m.ai_model_price_cached_input },
		{ name: 'price_cache_write', key: 'cacheWritePrice', label: m.ai_model_price_cache_write }
	] as const;
</script>

{#snippet providerFields(id: string, fields: ProviderFields, provider?: Provider)}
	<Field.Field>
		<Field.FieldLabel for="{id}-base-url">{m.ai_provider_base_url()}</Field.FieldLabel>
		<Input id="{id}-base-url" {...fields.base_url.as('url', provider?.baseUrl ?? '')} placeholder="https://" />
		<Field.FieldDescription>{m.ai_provider_base_url_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="{id}-api-key">{m.ai_provider_api_key()}</Field.FieldLabel>
		<Input
			id="{id}-api-key"
			{...fields._api_key.as('password')}
			autocomplete="off"
			required={provider === undefined}
		/>
		{#if provider !== undefined}
			<Field.FieldDescription>{m.ai_provider_api_key_keep()}</Field.FieldDescription>
		{/if}
	</Field.Field>
{/snippet}

{#snippet modelFields(id: string, fields: ModelFields, model?: Model)}
	<Field.Field>
		<Field.FieldLabel for="{id}-display-name">{m.ai_model_display_name()}</Field.FieldLabel>
		<Input id="{id}-display-name" {...fields.display_name.as('text', model?.displayName ?? '')} required />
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
						{...fields[price.name].as('text', model === undefined ? '0' : microToUsdInput(BigInt(model[price.key])))}
						inputmode="decimal"
						pattern={'\\d+(\\.\\d{1,6})?'}
						required
					/>
				</Field.Field>
			{/each}
		</div>
	</Field.Set>
	<Field.Field orientation="horizontal">
		<Switch id="{id}-enabled" name={fields.enabled.as('checkbox').name} checked={model?.enabled ?? true} />
		<Field.FieldContent>
			<Field.FieldLabel for="{id}-enabled">{m.ai_model_enabled()}</Field.FieldLabel>
			<Field.FieldDescription>{m.ai_model_enabled_hint()}</Field.FieldDescription>
		</Field.FieldContent>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-10">
	<div class="flex flex-col gap-1">
		<h2 class="text-xl font-semibold">{m.ai_nav_providers()}</h2>
		<p class="text-muted-foreground">{m.ai_providers_page_description()}</p>
	</div>

	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h3 class="text-lg font-semibold">{m.ai_providers_title()}</h3>
				<p class="text-sm text-muted-foreground">{m.ai_providers_description()}</p>
			</div>
			<div class="ms-auto">
				<FormDialog
					form={createProvider}
					label={m.ai_provider_create()}
					title={m.ai_provider_create()}
					submit={m.ai_provider_create_submit()}
					success={() => m.ai_provider_created()}
					variant="default"
					size="default"
				>
					<Field.Field>
						<Field.FieldLabel for="create-provider-vendor">{m.ai_provider_vendor()}</Field.FieldLabel>
						<FormSelect
							id="create-provider-vendor"
							name={createProvider.fields.vendor.as('text').name}
							required
							items={vendors.map((vendor) => ({ value: vendor, label: vendor }))}
						/>
					</Field.Field>
					{@render providerFields('create-provider', createProvider.fields)}
				</FormDialog>
			</div>
		</div>

		<Deferred value={aiProviders()}>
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
						{@const addModel = createModel.for(provider.id)}
						{@const editProvider = updateProvider.for(provider.id)}
						<Card.Root>
							<Card.Header>
								<Card.Title><h4>{provider.vendor}</h4></Card.Title>
								<Card.Description>
									{provider.baseUrl ?? m.ai_provider_default_url()}
									{#if provider.createdAt}
										· {m.ai_provider_created_on({ date: formatDate(provider.createdAt) })}
									{/if}
								</Card.Description>
								<Card.Action class="flex flex-wrap justify-end gap-2">
									<AiModelImport providerId={provider.id} vendor={provider.vendor} />
									<FormDialog
										form={addModel}
										label={m.ai_model_create()}
										title={m.ai_model_create_title({ provider: provider.vendor })}
										submit={m.ai_model_create_submit()}
										success={() => m.ai_model_created()}
									>
										<Field.Field>
											<Field.FieldLabel for="create-model-{provider.id}-model">{m.ai_model_id()}</Field.FieldLabel>
											<Input
												id="create-model-{provider.id}-model"
												{...addModel.fields.model.as('text')}
												autocomplete="off"
												spellcheck="false"
												required
											/>
											<Field.FieldDescription>{m.ai_model_id_hint()}</Field.FieldDescription>
										</Field.Field>
										{@render modelFields(`create-model-${provider.id}`, addModel.fields)}
									</FormDialog>
									<FormDialog
										form={editProvider}
										label={m.upstream_edit()}
										title={m.ai_provider_edit_title({ provider: provider.vendor })}
										submit={m.save()}
										success={() => m.ai_provider_updated()}
									>
										{@render providerFields(`edit-provider-${provider.id}`, editProvider.fields, provider)}
									</FormDialog>
									<ConfirmForm
										form={deleteProvider.for(provider.id)}
										label={m.upstream_delete()}
										title={m.ai_provider_delete_title({ provider: provider.vendor })}
										description={m.ai_provider_delete_description()}
										success={() => m.ai_provider_deleted()}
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
												{@const editModel = updateModel.for(model.id)}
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
																form={editModel}
																label={m.upstream_edit()}
																title={m.ai_model_edit_title({ model: model.displayName })}
																submit={m.save()}
																success={() => m.ai_model_updated()}
															>
																{@render modelFields(`edit-model-${model.id}`, editModel.fields, model)}
															</FormDialog>
															<ConfirmForm
																form={deleteModel.for(model.id)}
																label={m.upstream_delete()}
																title={m.ai_model_delete_title({ model: model.displayName })}
																description={m.ai_model_delete_description()}
																success={() => m.ai_model_deleted()}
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
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h3 class="text-lg font-semibold">{m.ai_memory_title()}</h3>
				<p class="text-sm text-muted-foreground">{m.ai_memory_hint()}</p>
			</div>
			{#if memory.configured}
				<Badge variant="secondary">{m.ai_memory_on()}</Badge>
				<div class="ms-auto">
					<ConfirmForm
						form={deleteMemoryBackend}
						label={m.ai_memory_delete()}
						title={m.ai_memory_delete_title()}
						description={m.ai_memory_delete_description()}
						success={() => m.ai_memory_deleted()}
						size="default"
					/>
				</div>
			{:else}
				<Badge variant="outline">{m.ai_memory_off()}</Badge>
			{/if}
		</div>
		<form {...setMemoryBackend.enhance(keepValues)}>
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="memory-base-url">{m.ai_memory_base_url()}</Field.FieldLabel>
					<Input
						id="memory-base-url"
						{...setMemoryBackend.fields.base_url.as('url', memory.baseUrl)}
						placeholder="https://"
						required
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="memory-api-key">{m.ai_provider_api_key()}</Field.FieldLabel>
					<Input id="memory-api-key" {...setMemoryBackend.fields._api_key.as('password')} autocomplete="off" />
					<Field.FieldDescription>
						{memory.hasApiKey ? m.ai_provider_api_key_keep() : m.ai_memory_api_key_hint()}
					</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="memory-bank-prefix">{m.ai_memory_bank_prefix()}</Field.FieldLabel>
					<Input
						id="memory-bank-prefix"
						{...setMemoryBackend.fields.bank_prefix.as('text', memory.bankPrefix || 'veritas')}
						pattern={'[a-z0-9\\-]{1,32}'}
						autocapitalize="none"
						spellcheck="false"
						required
					/>
					<Field.FieldDescription>{m.ai_memory_bank_prefix_hint()}</Field.FieldDescription>
				</Field.Field>
				<Button type="submit" class="self-start">{m.save()}</Button>
			</Field.FieldGroup>
		</form>
	</section>
</div>
