<script lang="ts">
	import { page } from '$app/state';

	/**
	 * The page's title in the browser: `parts`, the most specific first, then
	 * the site's name. Every page and `+error.svelte` sets its own, and no
	 * layout does: Svelte leaves a title in place when its page goes, so a
	 * layout's would not come back.
	 */
	let { parts }: { parts: string[] } = $props();
</script>

<svelte:head>
	<title>{[...parts, page.data.site.name].join(' · ')}</title>
</svelte:head>
