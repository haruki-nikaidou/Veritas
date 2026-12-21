<script lang="ts">
	import { page } from '$app/state';
	import { Button, Heading, Stack, Tile } from 'carbon-components-svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<Tile>
	<Stack gap={6}>
		<Stack gap={3}>
			<Heading type="heading-03">{page.status}</Heading>
			<p class="message">{page.error?.message}</p>
		</Stack>
		<div>
			<Button href="/sign-in" kind="tertiary">{m.sign_in_back()}</Button>
		</div>
	</Stack>
</Tile>

<style>
	.message {
		color: var(--cds-text-secondary);
	}
</style>
