<script lang="ts">
	import { page } from '$app/state';
	import { verifyContactLink } from '#lib/account.remote.js';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/** The link's form, `verifyContactLink.for(token)`: dropped when the page is left, with its outcome. */
	const verify = $derived(verifyContactLink.for(page.params.token ?? ''));

	// The outcome replaces the button below; only a failure needs a toast.
	toastForm(() => verify, () => null);

	/** Set once verified: the address, when the page knows it. */
	const verified = $derived(verify.result ? { address: verify.result.verified } : null);
</script>

<Card.Root class="mx-auto max-w-md">
	<Card.Header>
		<Card.Title><h1>{m.verify_title()}</h1></Card.Title>
		<Card.Description>{m.verify_description()}</Card.Description>
	</Card.Header>
	<Card.Content class="flex flex-col gap-4">
		{#if verified !== null}
			<Alert.Root>
				<Alert.Description>
					{verified.address === null ? m.verify_done() : m.verify_done_address({ address: verified.address })}
				</Alert.Description>
			</Alert.Root>
		{:else}
			<form {...verify}>
				<Button type="submit" class="w-full">{m.verify_confirm()}</Button>
			</form>
		{/if}
	</Card.Content>
</Card.Root>
