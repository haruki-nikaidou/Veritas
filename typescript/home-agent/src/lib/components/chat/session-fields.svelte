<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import type { SessionView } from '#lib/views.js';

	/**
	 * The settings of `session` that a form of `updateSession` does not show,
	 * as hidden fields: the form replaces all of them at once.
	 */
	let {
		fields,
		session,
		keep
	}: {
		fields: {
			session: RemoteFormField<string>;
			title: RemoteFormField<string>;
			model: RemoteFormField<string>;
			reasoning: RemoteFormField<string>;
			toolsets: RemoteFormField<string[]>;
			internet: RemoteFormField<boolean>;
		};
		session: SessionView;
		/** What the form keeps as it is: the title, or the model, thinking level, toolsets and internet access. */
		keep: 'title' | 'options';
	} = $props();
</script>

<input {...fields.session.as('hidden', session.id)} />
{#if keep === 'title'}
	<input {...fields.title.as('hidden', session.title)} />
{:else}
	<input {...fields.model.as('hidden', session.modelId ?? '')} />
	<input {...fields.reasoning.as('hidden', session.reasoning ?? '')} />
	{#each session.toolsets as namespace (namespace)}
		<input type="hidden" name={fields.toolsets.as('checkbox', namespace).name} value={namespace} />
	{/each}
	{#if session.internet}
		<input {...fields.internet.as('hidden', true)} />
	{/if}
{/if}
