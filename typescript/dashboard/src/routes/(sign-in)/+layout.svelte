<script lang="ts">
	import { asset } from '$app/paths';
	import { page } from '$app/state';
	import { Stack } from 'carbon-components-svelte';
	import type { LayoutProps } from './$types';

	/** Pages for visitors who are not (yet) signed in: sign-in, consent, invitations. */
	let { children }: LayoutProps = $props();
</script>

<main>
	<Stack gap={6}>
		<Stack gap={3} align="center">
			<img src={asset('logo.svg')} alt="" />
			<p class="site">{page.data.site.name}</p>
		</Stack>
		{@render children()}
	</Stack>
</main>

<style>
	/* A narrow column in the middle of the page. */
	main {
		display: flex;
		flex-direction: column;
		justify-content: center;
		width: 100%;
		max-width: 24rem;
		min-height: 100svh;
		margin-inline: auto;
		padding: var(--cds-spacing-09) var(--cds-spacing-06);
	}

	img {
		width: var(--cds-spacing-10);
		height: var(--cds-spacing-10);
	}

	.site {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
		text-align: center;
	}
</style>
