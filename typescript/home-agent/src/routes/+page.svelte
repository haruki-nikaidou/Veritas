<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { ArrowDown01Icon, BulbIcon, ChatBotIcon, Globe02Icon, Wrench01Icon } from '@hugeicons/core-free-icons';
	import { toast } from 'svelte-sonner';
	import PageHeader from '#lib/components/page-header.svelte';
	import PromptInput from '#lib/components/chat/prompt-input.svelte';
	import ReasoningSlider from '#lib/components/chat/reasoning-slider.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { Checkbox } from 'ui-shadcn/checkbox';
	import * as DropdownMenu from 'ui-shadcn/dropdown-menu';
	import * as Empty from 'ui-shadcn/empty';
	import * as Field from 'ui-shadcn/field';
	import * as InputGroup from 'ui-shadcn/input-group';
	import * as Popover from 'ui-shadcn/popover';
	import { Switch } from 'ui-shadcn/switch';
	import { errorMessage } from '#lib/errors.js';
	import { m } from '#lib/paraglide/messages.js';
	import { options, startSession } from '#lib/sessions.remote.js';
	import { levelFor, reasoningLabel, type ReasoningLevel } from '#lib/views.js';

	const choices = $derived(await options());

	let text = $state('');
	let sending = $state(false);
	// The member's picks, until they make one: what they chose last, else the defaults.
	let pickedModel = $state<string | null>(null);
	let pickedReasoning = $state<ReasoningLevel | null | undefined>(undefined);
	let pickedToolsets = $state<string[] | null>(null);
	let internet = $state(false);

	const model = $derived(
		pickedModel ??
			choices.models.find((item) => item.id === choices.preferences.modelId)?.id ??
			choices.defaultModelId ??
			choices.models[0]?.id ??
			null
	);
	const chosen = $derived(choices.models.find((item) => item.id === model));
	const modelName = $derived(chosen?.name ?? m.composer_no_model());
	// A level the model does not take falls back to its own.
	const reasoning = $derived(
		levelFor(chosen, pickedReasoning === undefined ? choices.preferences.reasoning : pickedReasoning)
	);
	const toolsets = $derived(
		pickedToolsets ?? choices.toolsets.filter((toolset) => toolset.defaultOn).map((toolset) => toolset.namespace)
	);

	function toggleToolset(namespace: string, on: boolean) {
		pickedToolsets = on ? [...toolsets, namespace] : toolsets.filter((item) => item !== namespace);
	}

	async function send() {
		sending = true;
		try {
			const { id } = await startSession({
				text: text.trim(),
				// The default model stays the session's: a later default applies to it too.
				modelId: model === choices.defaultModelId ? null : model,
				reasoning,
				toolsets,
				internet
			});
			text = '';
			await goto(resolve('/s/[id]', { id }));
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			sending = false;
		}
	}
</script>

<PageTitle parts={[m.nav_new_conversation()]} />

<PageHeader>
	<h1 class="truncate text-sm font-medium">{m.nav_new_conversation()}</h1>
</PageHeader>

<div class="flex min-h-0 flex-1 flex-col items-center justify-center gap-6 overflow-y-auto px-4 py-8 max-sm:px-3">
	<Empty.Root class="flex-none">
		<Empty.Header>
			<Empty.Media variant="icon"><HugeiconsIcon icon={ChatBotIcon} strokeWidth={2} /></Empty.Media>
			<Empty.Title>{m.composer_title()}</Empty.Title>
			<Empty.Description>{m.composer_description()}</Empty.Description>
		</Empty.Header>
	</Empty.Root>

	<div class="w-full max-w-3xl">
		<PromptInput bind:value={text} disabled={sending} placeholder={m.composer_placeholder()} onsend={send}>
			{#snippet tools()}
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<InputGroup.Button {...props} size="sm" variant="outline" aria-label={m.composer_model_label({ model: modelName })}>
								<span class="max-w-40 truncate">{modelName}</span>
								<HugeiconsIcon icon={ArrowDown01Icon} strokeWidth={2} />
							</InputGroup.Button>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content align="start" class="w-56">
						<DropdownMenu.Group>
							<DropdownMenu.Label>{m.composer_model()}</DropdownMenu.Label>
							<DropdownMenu.RadioGroup bind:value={() => model ?? '', (next) => (pickedModel = next)}>
								{#each choices.models as item (item.id)}
									<DropdownMenu.RadioItem value={item.id} closeOnSelect>
										{item.name}
										{#if item.id === choices.defaultModelId}
											<span class="ms-auto text-xs text-muted">{m.composer_default()}</span>
										{/if}
									</DropdownMenu.RadioItem>
								{:else}
									<DropdownMenu.Item disabled>{m.composer_no_model()}</DropdownMenu.Item>
								{/each}
							</DropdownMenu.RadioGroup>
						</DropdownMenu.Group>
					</DropdownMenu.Content>
				</DropdownMenu.Root>
				{#if chosen !== undefined && chosen.levels.length > 0}
					<Popover.Root>
						<Popover.Trigger>
							{#snippet child({ props })}
								<InputGroup.Button {...props} size="sm" variant="outline">
									<HugeiconsIcon icon={BulbIcon} strokeWidth={2} />
									{reasoning !== null
										? reasoningLabel(reasoning)
										: chosen.defaultLevel !== null
											? reasoningLabel(chosen.defaultLevel)
											: m.reasoning()}
								</InputGroup.Button>
							{/snippet}
						</Popover.Trigger>
						<Popover.Content align="start" class="w-72">
							<Field.FieldSet>
								<Field.FieldLegend variant="label">{m.reasoning()}</Field.FieldLegend>
								<Field.FieldDescription>{m.reasoning_description()}</Field.FieldDescription>
								<ReasoningSlider model={chosen} bind:value={() => reasoning, (next) => (pickedReasoning = next)} />
							</Field.FieldSet>
						</Popover.Content>
					</Popover.Root>
				{/if}
				<Popover.Root>
					<Popover.Trigger>
						{#snippet child({ props })}
							<InputGroup.Button {...props} size="sm" variant="outline">
								<HugeiconsIcon icon={Wrench01Icon} strokeWidth={2} />
								{m.composer_toolsets({ count: toolsets.length })}
							</InputGroup.Button>
						{/snippet}
					</Popover.Trigger>
					<Popover.Content align="start" class="max-h-96 w-80 overflow-y-auto">
						<Field.FieldSet>
							<Field.FieldLegend variant="label">{m.composer_toolsets_title()}</Field.FieldLegend>
							<Field.FieldDescription>{m.composer_toolsets_description()}</Field.FieldDescription>
							<Field.FieldGroup class="gap-3">
								{#each choices.toolsets as toolset (toolset.namespace)}
									<Field.Field orientation="horizontal">
										<Checkbox
											id="toolset-{toolset.namespace}"
											checked={toolsets.includes(toolset.namespace)}
											onCheckedChange={(on) => toggleToolset(toolset.namespace, on)}
										/>
										<Field.FieldContent>
											<Field.FieldLabel for="toolset-{toolset.namespace}">
												<code class="text-xs">{toolset.namespace}</code>
											</Field.FieldLabel>
											<Field.FieldDescription>{toolset.description}</Field.FieldDescription>
										</Field.FieldContent>
									</Field.Field>
								{:else}
									<p class="text-sm text-muted">{m.composer_no_toolsets()}</p>
								{/each}
							</Field.FieldGroup>
						</Field.FieldSet>
					</Popover.Content>
				</Popover.Root>
				<label class="flex items-center gap-2 px-1 text-sm text-foreground">
					<HugeiconsIcon icon={Globe02Icon} strokeWidth={2} class="size-4 text-muted" />
					<span>{m.composer_internet()}</span>
					<Switch bind:checked={internet} size="sm" />
				</label>
			{/snippet}
		</PromptInput>
		<p class="mt-2 text-center text-xs text-muted">
			{choices.search ? m.composer_search_on() : m.composer_search_off()}
		</p>
	</div>
</div>
