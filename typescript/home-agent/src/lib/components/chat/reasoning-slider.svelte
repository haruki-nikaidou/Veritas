<script lang="ts">
	import { Slider } from '#lib/components/ui/slider/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { reasoningLabel, type ModelChoice, type ReasoningLevel } from '#lib/views.js';

	/**
	 * The thinking level of `model`, a slider over the levels it takes.
	 * `value` `null` is the model's own level, which the slider sits at when
	 * it is known; moving it picks a level. With `name`, a hidden field
	 * submits the level (empty: the model's own).
	 */
	let {
		model,
		value = $bindable(null),
		name
	}: {
		model: ModelChoice | undefined;
		value?: ReasoningLevel | null;
		name?: string;
	} = $props();

	const levels = $derived(model?.levels ?? []);
	const shown = $derived(value ?? model?.defaultLevel ?? levels[0]);
	const current = $derived(
		value !== null ? reasoningLabel(value) : model?.defaultLevel ? m.reasoning_own_level({ level: reasoningLabel(model.defaultLevel) }) : m.reasoning_own()
	);
</script>

{#if name !== undefined}
	<input type="hidden" {name} value={value ?? ''} />
{/if}
{#if shown === undefined}
	<p class="text-sm text-muted-foreground">{m.reasoning_none()}</p>
{:else}
	<div class="flex flex-col gap-3">
		<p class="text-sm font-medium" aria-live="polite">{current}</p>
		<Slider
			type="single"
			min={0}
			max={Math.max(levels.length - 1, 1)}
			step={1}
			value={levels.indexOf(shown)}
			disabled={levels.length < 2}
			onValueChange={(index) => (value = levels[index] ?? value)}
			thumbLabel={m.reasoning()}
			thumbValueText={current}
		/>
		<div class="flex justify-between gap-2 text-xs text-muted-foreground">
			<span>{reasoningLabel(levels[0])}</span>
			<span>{reasoningLabel(levels[levels.length - 1])}</span>
		</div>
	</div>
{/if}
