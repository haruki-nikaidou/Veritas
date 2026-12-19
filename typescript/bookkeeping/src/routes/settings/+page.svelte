<script lang="ts">
	import { IconPlus } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { createCurrency, currencySettings, deleteCurrency, setBase, setRate } from '#lib/settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const data = $derived(await currencySettings());

	toastForm(() => createCurrency, () => m.done_currency_created());

	const base = $derived(data.currencies.find((c) => c.isBase));
	const first = $derived(data.currencies.length === 0);
	const codes = $derived(
		data.codes.filter((code) => !data.currencies.some((c) => c.code === code)).map((code) => ({ value: code, label: code }))
	);
	let code = $state('');
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_settings()}</h1>
		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.settings_currencies()}</h2></Card.Title>
				<Card.Description>{m.settings_currencies_description()}</Card.Description>
			</Card.Header>
			<Card.Content class="flex flex-col gap-6">
				{#if data.currencies.length > 0}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.settings_code()}</Table.Head>
								<Table.Head>{m.settings_rate()}</Table.Head>
								<Table.Head class="text-end"><span class="sr-only">{m.actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each data.currencies as currency (currency.code)}
								{@const rate = setRate.for(currency.code)}
								<Table.Row>
									<Table.Cell class="font-mono">
										{currency.code}
										{#if currency.isBase}<Badge variant="secondary" class="ms-2">{m.settings_base()}</Badge>{/if}
									</Table.Cell>
									<Table.Cell class="tabular-nums">
										{#if currency.isBase}—{:else}1 {currency.code} = {currency.rate} {base?.code}{/if}
									</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											{#if !currency.isBase}
												<FormDialog
													form={rate}
													label={m.settings_set_rate()}
													title={m.settings_set_rate_title({ code: currency.code })}
													submit={m.save()}
													success={() => m.done_rate_set()}
												>
													<Field.Field>
														<Field.FieldLabel for="rate-{currency.code}">
															{m.settings_rate_in({ base: base?.code ?? '' })}
														</Field.FieldLabel>
														<Input
															id="rate-{currency.code}"
															{...rate.fields.rate.as('text', currency.rate)}
															inputmode="decimal"
															required
														/>
													</Field.Field>
												</FormDialog>
												<ConfirmForm
													form={setBase.for(currency.code)}
													label={m.settings_make_base()}
													title={m.settings_make_base_title({ code: currency.code })}
													description={m.settings_make_base_description()}
													confirm={m.settings_make_base()}
													variant="outline"
													success={() => m.done_base_set()}
												/>
											{/if}
											<ConfirmForm
												form={deleteCurrency.for(currency.code)}
												label={m.delete()}
												title={m.settings_delete_title({ code: currency.code })}
												description={m.settings_delete_description()}
												confirm={m.delete()}
												success={() => m.done_currency_deleted()}
											/>
										</div>
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
				<form {...createCurrency} class="flex flex-col gap-4">
					<input {...createCurrency.fields.first.as('hidden', String(first))} />
					<div class="flex flex-wrap items-end gap-3">
						<Field.Field class="w-36">
							<Field.FieldLabel for="new-code">{m.settings_code()}</Field.FieldLabel>
							<FormCombobox
								id="new-code"
								name={createCurrency.fields.code.as('text').name}
								items={codes}
								bind:value={code}
								required
							/>
						</Field.Field>
						{#if !first}
							<Field.Field class="w-48">
								<Field.FieldLabel for="new-rate">{m.settings_rate_in({ base: base?.code ?? '' })}</Field.FieldLabel>
								<Input id="new-rate" {...createCurrency.fields.rate.as('text')} inputmode="decimal" required autocomplete="off" />
							</Field.Field>
						{/if}
						<Button type="submit"><IconPlus data-icon="inline-start" />{m.settings_add_currency()}</Button>
					</div>
					{#if first}
						<p class="text-sm text-muted-foreground">{m.settings_first_hint()}</p>
					{/if}
				</form>
			</Card.Content>
		</Card.Root>
	</div>
</div>
