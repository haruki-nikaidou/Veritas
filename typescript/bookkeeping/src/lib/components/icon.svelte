<script lang="ts">
	/**
	 * A member-chosen Iconify icon (`prefix:name`), served by this app. It is
	 * a mask over the text colour, so it follows the theme. `size` is Carbon's
	 * icon size: `sm` is 16px, `md` 20px.
	 */
	let { icon, size = 'sm' }: { icon: string; size?: 'sm' | 'md' } = $props();

	const url = $derived(/^[a-z0-9-]+:[a-z0-9-]+$/.test(icon) ? `url('/icons/${icon.replace(':', '/')}.svg')` : null);
</script>

{#if url !== null}
	<span
		aria-hidden="true"
		class="icon"
		class:md={size === 'md'}
		style:mask="{url} center / contain no-repeat"
		style:-webkit-mask="{url} center / contain no-repeat"
	></span>
{/if}

<style>
	.icon {
		display: inline-block;
		flex-shrink: 0;
		inline-size: var(--cds-icon-size-01);
		block-size: var(--cds-icon-size-01);
		background-color: currentColor;
	}

	.md {
		inline-size: var(--cds-icon-size-02);
		block-size: var(--cds-icon-size-02);
	}
</style>
