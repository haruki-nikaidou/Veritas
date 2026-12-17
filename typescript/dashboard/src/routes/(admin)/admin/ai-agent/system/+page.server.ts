import { error, fail } from '@sveltejs/kit';
import { ProviderServiceDefinition } from 'app-protobuf/ai_agent/api/provider';
import { SettingsServiceDefinition } from 'app-protobuf/ai_agent/api/settings';
import { can } from '#lib/abilities.js';
import type { FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { optional, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

/** A form's whole number field; `null` when it is not one. */
function integerOf(data: FormData, name: string): number | null {
	const text = field(data, name).trim();
	return /^\d{1,9}$/.test(text) ? Number(text) : null;
}

/**
 * The agent's settings, and the models a run may default to, streaming in
 * after the page: the enabled ones, and the current default whatever its
 * state. A member who may not manage the agent is refused before the page
 * renders.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) error(403, m.error_denied());
	// Awaited first: a failure here must not leave the streamed list's rejection unhandled.
	const agent = await required(locals.grpc.api(SettingsServiceDefinition).getAgentSettings({}));
	const defaultModelId = agent.defaultModelId ?? null;
	return {
		settings: {
			systemPrompt: agent.systemPrompt,
			defaultModelId,
			maxTurns: agent.maxTurns,
			maxOutputTokens: agent.maxOutputTokens
		},
		models: required(locals.grpc.api(ProviderServiceDefinition).listProviders({})).then(({ providers }) =>
			providers.flatMap((provider) =>
				provider.models
					.filter((model) => model.enabled || model.id === defaultModelId)
					.map((model) => ({ id: model.id, label: `${model.displayName} (${provider.vendor})` }))
			)
		)
	};
};

export const actions = {
	/** Replace the agent's settings; an empty default model is none. */
	settings: async ({ locals, request }) => {
		const data = await request.formData();
		const maxTurns = integerOf(data, 'max_turns');
		const maxOutputTokens = integerOf(data, 'max_output_tokens');
		if (maxTurns === null || maxOutputTokens === null) {
			return fail(400, { error: 'invalid' } satisfies FormError);
		}
		try {
			await locals.grpc.api(SettingsServiceDefinition).updateAgentSettings({
				systemPrompt: field(data, 'system_prompt').trim(),
				defaultModelId: optional(data, 'default_model_id'),
				maxTurns,
				maxOutputTokens
			});
			return { done: 'settings' as const };
		} catch (e) {
			return refusedForm(e);
		}
	}
} satisfies Actions;
