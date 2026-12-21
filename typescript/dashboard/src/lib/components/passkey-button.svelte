<script lang="ts">
	import { Button } from 'carbon-components-svelte';
	import FingerprintRecognition from 'carbon-icons-svelte/lib/FingerprintRecognition.svelte';
	import { refreshAll } from '$app/navigation';
	import { onMount } from 'svelte';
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
	/**
	 * Whether a ceremony holds a credential and is finishing. The autofill
	 * and the button can both get one; the second to finish would spend the
	 * same sign-in again, whose request the first already used up.
	 */
	let finishing = false;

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
		if (credential === null || finishing) return;
		finishing = true;
		busy = true;
		try {
			const reply = await finish(credential);
			// Only a step that keeps the visitor here lets a new ceremony finish;
			// one that sends them on stays the only one while the page leaves.
			if (!('location' in reply)) finishing = false;
			await settle(reply);
		} catch (error) {
			finishing = false;
			throw error;
		} finally {
			busy = false;
		}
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
		// Without WebAuthn (an insecure context, a browser without it) there is nothing to offer.
		if (!autofill || mode !== 'sign-in' || typeof PublicKeyCredential === 'undefined') return;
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

<Button kind="tertiary" fullWidth icon={FingerprintRecognition} disabled={!hydrated || busy} onclick={start}>
	{label}
</Button>
<noscript><p class="needs-javascript">{m.passkey_needs_javascript()}</p></noscript>

<style>
	.needs-javascript {
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
	}
</style>