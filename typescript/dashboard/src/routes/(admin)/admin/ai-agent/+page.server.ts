import { fail, redirect } from '@sveltejs/kit';
import { ProviderServiceDefinition } from 'app-protobuf/ai_agent/api/provider';
import { SettingsServiceDefinition } from 'app-protobuf/ai_agent/api/settings';
import { can } from '#lib/abilities.js';
import type { FormError } from '#lib/form-error.js';
import { usdInputToMicro } from '#lib/money.js';
import { attempt, optional, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

const INVALID = () => fail(400, { error: 'invalid' } satisfies FormError);

/** A model's four prices from a form, in micro-USD per million tokens; `null` when one is not a USD amount. */
function pricesOf(data: FormData) {
	const inputPrice = usdInputToMicro(field(data, 'price_input'));
	const outputPrice = usdInputToMicro(field(data, 'price_output'));
	const cachedInputPrice = usdInputToMicro(field(data, 'price_cached_input'));
	const cacheWritePrice = usdInputToMicro(field(data, 'price_cache_write'));
	if (inputPrice === null || outputPrice === null || cachedInputPrice === null || cacheWritePrice === null) {
		return null;
	}
	return { inputPrice, outputPrice, cachedInputPrice, cacheWritePrice };
}

/** A form's whole number field; `null` when it is not one. */
function integerOf(data: FormData, name: string): number | null {
	const text = field(data, name).trim();
	return /^\d{1,9}$/.test(text) ? Number(text) : null;
}

/**
 * The providers with their models (streaming in after the page; prices are
 * micro-USD per million tokens, as decimal strings), the vendors a provider
 * may be, the agent's settings and the memory backend. A member who may only
 * control spending goes to the spend page.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'ai_agent.manage')) redirect(307, '/admin/ai-agent/spend');
	const providers = locals.grpc.api(ProviderServiceDefinition);
	const settings = locals.grpc.api(SettingsServiceDefinition);
	// Awaited first: a failure here must not leave the streamed list's rejection unhandled.
	const [{ vendors }, agent, memory] = await Promise.all([
		required(providers.listVendors({})),
		required(settings.getAgentSettings({})),
		required(settings.getMemoryBackend({}))
	]);
	return {
		vendors,
		providers: required(providers.listProviders({})).then(({ providers }) =>
			providers.map((provider) => ({
				id: provider.id,
				vendor: provider.vendor,
				baseUrl: provider.baseUrl ?? null,
				createdAt: provider.createdAt ?? null,
				models: provider.models.map((model) => ({
					id: model.id,
					model: model.model,
					displayName: model.displayName,
					enabled: model.enabled,
					inputPrice: model.inputPrice.toString(),
					outputPrice: model.outputPrice.toString(),
					cachedInputPrice: model.cachedInputPrice.toString(),
					cacheWritePrice: model.cacheWritePrice.toString()
				}))
			}))
		),
		settings: {
			systemPrompt: agent.systemPrompt,
			defaultModelId: agent.defaultModelId ?? null,
			maxTurns: agent.maxTurns,
			maxOutputTokens: agent.maxOutputTokens
		},
		memory: {
			configured: memory.configured,
			baseUrl: memory.baseUrl,
			bankPrefix: memory.bankPrefix,
			hasApiKey: memory.hasApiKey
		}
	};
};

export const actions = {
	/** Add a provider; an empty base URL is the vendor's own API. */
	create_provider: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(ProviderServiceDefinition).createProvider({
				vendor: field(data, 'vendor'),
				baseUrl: optional(data, 'base_url'),
				apiKey: field(data, 'api_key').trim()
			});
			return { done: 'provider_created' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Change a provider's base URL; an empty API key keeps the current one. */
	update_provider: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(ProviderServiceDefinition).updateProvider({
				id: field(data, 'id'),
				baseUrl: optional(data, 'base_url'),
				apiKey: optional(data, 'api_key')
			});
			return { done: 'provider_updated' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Delete a provider with its models; recorded usage stays. */
	delete_provider: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(ProviderServiceDefinition).deleteProvider({ id });
			return { done: 'provider_deleted' as const };
		});
	},
	/** Add a model to a provider, priced in USD per million tokens. */
	create_model: async ({ locals, request }) => {
		const data = await request.formData();
		const prices = pricesOf(data);
		if (prices === null) return INVALID();
		try {
			await locals.grpc.api(ProviderServiceDefinition).createModel({
				providerId: field(data, 'provider_id'),
				model: field(data, 'model').trim(),
				displayName: field(data, 'display_name').trim(),
				enabled: data.has('enabled'),
				...prices
			});
			return { done: 'model_created' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Change a model's name, state and prices; its model ID stays. */
	update_model: async ({ locals, request }) => {
		const data = await request.formData();
		const prices = pricesOf(data);
		if (prices === null) return INVALID();
		try {
			await locals.grpc.api(ProviderServiceDefinition).updateModel({
				id: field(data, 'id'),
				displayName: field(data, 'display_name').trim(),
				enabled: data.has('enabled'),
				...prices
			});
			return { done: 'model_updated' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	delete_model: async ({ locals, request }) => {
		const id = field(await request.formData(), 'id');
		return attempt(async () => {
			await locals.grpc.api(ProviderServiceDefinition).deleteModel({ id });
			return { done: 'model_deleted' as const };
		});
	},
	/** Replace the agent's settings; an empty default model is none. */
	settings: async ({ locals, request }) => {
		const data = await request.formData();
		const maxTurns = integerOf(data, 'max_turns');
		const maxOutputTokens = integerOf(data, 'max_output_tokens');
		if (maxTurns === null || maxOutputTokens === null) return INVALID();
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
	},
	/** Point memory at a Hindsight server; an empty API key keeps the current one. */
	memory: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(SettingsServiceDefinition).setMemoryBackend({
				baseUrl: field(data, 'base_url').trim(),
				apiKey: optional(data, 'api_key'),
				bankPrefix: field(data, 'bank_prefix').trim()
			});
			return { done: 'memory' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Turn memory off; what Hindsight holds stays there. */
	delete_memory: async ({ locals }) =>
		attempt(async () => {
			await locals.grpc.api(SettingsServiceDefinition).deleteMemoryBackend({});
			return { done: 'memory_deleted' as const };
		})
} satisfies Actions;
