<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { IconFingerprint } from '@tabler/icons-svelte';
	import { onMount } from 'svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formErrorMessage } from '#lib/form-error.js';
	import { m } from '#lib/paraglide/messages.js';
	import { createCredential, follow, getCredential, type PasskeyDetour } from '#lib/passkey.js';

	/**
	 * A passkey ceremony on the page's remote commands `begin` (answers
	 * `{ options }`) and `finish` (takes the credential): signing in with
	 * one, or enrolling a new one. A step that answers a detour goes there,
	 * or shows why it was refused; a finished one refreshes the page and
	 * calls `ondone`. With `autofill`, the page's passkeys are also offered
	 * in the browser's autofill of the `username webauthn` field.
	 */
	let {
		mode,
		autofill = false,
		label,
		begin,
		finish,
		onerror,
		ondone
	}: {
		mode: 'sign-in' | 'enrol';
		autofill?: boolean;
		label: string;
		begin: () => Promise<{ options: string } | PasskeyDetour>;
		finish: (credential: string) => Promise<{ done: string } | PasskeyDetour>;
		/** Why the ceremony failed, or `null` when a new one starts. */
		onerror: (message: string | null) => void;
		ondone?: () => void;
	} = $props();

	let hydrated = $state(false);
	let busy = $state(false);
	/** The autofill request waiting in the background, if any. */
	let conditional: AbortController | null = null;

	/** Go where a step answered: elsewhere, why it was refused, or done. */
	async function settle(reply: { done: string } | PasskeyDetour) {
		if ('location' in reply) await follow(reply.location);
		else if ('refused' in reply) onerror(reply.refused);
		else {
			await refreshAll();
			ondone?.();
		}
	}

	/** Run one ceremony, and apply where its steps send the visitor. */
	async function ceremony(mediation: CredentialMediationRequirement | undefined, signal: AbortSignal) {
		const started = await begin();
		if (!('options' in started)) return settle(started);
		const credential =
			mode === 'enrol'
				? await createCredential(started.options)
				: await getCredential(started.options, mediation, signal);
		if (credential === null) return;
		await settle(await finish(credential));
	}

	async function start() {
		conditional?.abort();
		conditional = null;
		busy = true;
		onerror(null);
		try {
			await ceremony(undefined, new AbortController().signal);
		} catch {
			onerror(formErrorMessage({ error: 'passkey_failed' }));
		} finally {
			busy = false;
		}
	}

	onMount(() => {
		hydrated = true;
		if (!autofill || mode !== 'sign-in') return;
		const controller = new AbortController();
		conditional = controller;
		PublicKeyCredential.isConditionalMediationAvailable?.()
			.then((available) => (available ? ceremony('conditional', controller.signal) : undefined))
			.catch(() => {
				// The autofill is a convenience: the button still works.
			});
		return () => controller.abort();
	});
</script>

<Button variant="outline" class="w-full" disabled={!hydrated || busy} onclick={start}>
	<IconFingerprint data-icon="inline-start" />
	{label}
</Button>
<noscript><p class="text-sm text-muted-foreground">{m.passkey_needs_javascript()}</p></noscript>
