<script lang="ts">
	import { mode } from "mode-watcher";
	import { Toaster as Sonner, type ToasterProps as SonnerProps } from "svelte-sonner";
	import { HugeiconsIcon } from "@hugeicons/svelte"
	import { Loading03Icon } from '@hugeicons/core-free-icons';
	import { CheckmarkCircle02Icon } from '@hugeicons/core-free-icons';
	import { MultiplicationSignCircleIcon } from '@hugeicons/core-free-icons';
	import { InformationCircleIcon } from '@hugeicons/core-free-icons';
	import { Alert02Icon } from '@hugeicons/core-free-icons';
	import { Cancel01Icon } from '@hugeicons/core-free-icons';

	let { toastOptions, ...restProps }: SonnerProps = $props();

	// Not HeroUI's `.toast`: it collapses every toast without `data-frontmost`, which svelte-sonner never sets.
	// The `!` utilities beat svelte-sonner's own stylesheet, which is unlayered.
	const toastClasses = {
		toast:
			"group/toast flex w-full items-start gap-x-1.5 rounded-[min(32px,var(--radius-3xl))] bg-surface px-4 py-3 font-sans text-sm text-overlay-foreground shadow-overlay focus-visible:shadow-overlay! focus-visible:outline-2! focus-visible:outline-offset-2! focus-visible:outline-focus! data-[expanded=false]:data-[front=false]:overflow-hidden data-[expanded=false]:data-[front=false]:*:opacity-0 data-[invert=true]:bg-foreground data-[invert=true]:text-background data-[invert=true]:**:data-title:text-background data-[invert=true]:**:data-description:text-background/70!",
		content: "toast__content flex-1",
		icon: "toast__indicator relative size-6",
		title: "toast__title",
		description: "toast__description text-muted!",
		success: "toast--success",
		error: "toast--danger",
		warning: "toast--warning",
		info: "toast--accent",
		actionButton: "button button--sm button--primary shrink-0 self-center",
		cancelButton: "button button--sm button--tertiary shrink-0 self-center",
		closeButton:
			"close-button close-button--default toast__close-button group-hover/toast:pointer-events-auto group-hover/toast:opacity-100 focus-visible:pointer-events-auto focus-visible:opacity-100 pointer-coarse:pointer-events-auto pointer-coarse:opacity-100",
	};
</script>

<Sonner
	theme={mode.current}
	class="toaster group"
	gap={12}
	style="--success-bg: color-mix(in oklab, var(--success) 15%, var(--surface)); --success-text: var(--success-soft-foreground); --warning-bg: color-mix(in oklab, var(--warning) 15%, var(--surface)); --warning-text: var(--warning-soft-foreground); --error-bg: color-mix(in oklab, var(--danger) 15%, var(--surface)); --error-text: var(--danger-soft-foreground); --info-bg: color-mix(in oklab, var(--accent) 15%, var(--surface)); --info-text: var(--accent-soft-foreground);"
	toastOptions={{
		unstyled: true,
		...toastOptions,
		classes: { ...toastClasses, ...toastOptions?.classes },
	}}
	{...restProps}
>
	{#snippet loadingIcon()}
		<HugeiconsIcon icon={Loading03Icon} strokeWidth={2} class="size-4 animate-spin" />
	{/snippet}
	{#snippet successIcon()}
		<HugeiconsIcon icon={CheckmarkCircle02Icon} strokeWidth={2} class="size-4" />
	{/snippet}
	{#snippet errorIcon()}
		<HugeiconsIcon icon={MultiplicationSignCircleIcon} strokeWidth={2} class="size-4" />
	{/snippet}
	{#snippet infoIcon()}
		<HugeiconsIcon icon={InformationCircleIcon} strokeWidth={2} class="size-4" />
	{/snippet}
	{#snippet warningIcon()}
		<HugeiconsIcon icon={Alert02Icon} strokeWidth={2} class="size-4" />
	{/snippet}
	{#snippet closeIcon()}
		<HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} data-slot="close-button-icon" />
	{/snippet}
</Sonner>
