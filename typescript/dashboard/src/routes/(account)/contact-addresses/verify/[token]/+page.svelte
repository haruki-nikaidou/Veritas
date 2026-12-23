<script lang="ts">
	import { page } from '$app/state';
	import { Button, Callout, Heading, Stack, Text, Tile } from 'carbon-components-svelte';
	import { verifyContactLink } from '#lib/account.remote.js';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/** The link's form, `verifyContactLink.for(token)`: dropped when the page is left, with its outcome. */
	const verify = $derived(verifyContactLink.for(page.params.token ?? ''));

	// The outcome replaces the button below; only a failure needs a toast.
	toastForm(() => verify, () => null);

	/** Set once verified: the address, when the page knows it. */
	const verified = $derived(verify.result ? { address: verify.result.verified } : null);
</script>

<PageTitle parts={[m.verify_title()]} />

<div class="frame">
	<Tile>
		<Stack gap={6}>
			<Stack gap={3}>
				<Heading type="heading-04">{m.verify_title()}</Heading>
				<Text color="secondary">{m.verify_description()}</Text>
			</Stack>
			{#if verified !== null}
				<Callout
					kind="success"
					lowContrast
					fullWidth
					subtitleText={verified.address === null
						? m.verify_done()
						: m.verify_done_address({ address: verified.address })}
				/>
			{:else}
				<form {...verify}>
					<Button type="submit" fullWidth>{m.verify_confirm()}</Button>
				</form>
			{/if}
		</Stack>
	</Tile>
</div>

<style>
	.frame {
		max-width: 28rem;
		margin-inline: auto;
	}
</style>
