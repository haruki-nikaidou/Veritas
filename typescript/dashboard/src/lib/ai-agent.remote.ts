import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ProviderServiceDefinition } from 'app-protobuf/ai_agent/api/provider';
import { SettingsServiceDefinition } from 'app-protobuf/ai_agent/api/settings';
import { microToUsdInput, usdInputToMicro } from '#lib/money.js';
import { attempt, refusedForm, required } from '#lib/server/admin.js';
import { checked, field, optional, refuse } from '#lib/server/form.js';

/**
 * The AI agent's providers, models, memory backend and settings, for the
 * admin console's AI agent pages. ProviderService and SettingsService take
 * `ai_agent.manage` for every call, so a member without it is refused the
 * pages. Prices are micro-USD per million tokens, as decimal strings.
 */

const providers = () => getRequestEvent().locals.grpc.api(ProviderServiceDefinition);
const settings = () => getRequestEvent().locals.grpc.api(SettingsServiceDefinition);

/** The vendors a provider may be. */
export const aiVendors = query(async () => {
	const { vendors } = await required(providers().listVendors({}));
	return vendors;
});

/** The providers with their models. */
export const aiProviders = query(async () => {
	const { providers: list } = await required(providers().listProviders({}));
	return list.map((provider) => ({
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
	}));
});

/** Add a provider; an empty base URL is the vendor's own API. */
export const createProvider = form(
	'unchecked',
	async (data: { vendor: string; base_url: string; _api_key: string }) => {
		try {
			await providers().createProvider({
				vendor: field(data, 'vendor'),
				baseUrl: optional(data, 'base_url'),
				apiKey: field(data, '_api_key').trim()
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'provider_created' as const };
	}
);

/** Change the base URL of provider `updateProvider.for(id)`; an empty API key keeps the current one. */
export const updateProvider = form('unchecked', async (data: { id: string; base_url: string; _api_key: string }) => {
	try {
		await providers().updateProvider({
			id: field(data, 'id'),
			baseUrl: optional(data, 'base_url'),
			apiKey: optional(data, '_api_key')
		});
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'provider_updated' as const };
});

/** Delete provider `deleteProvider.for(id)` with its models; recorded usage stays. */
export const deleteProvider = form('unchecked', async (data: { id: string }) => {
	await attempt(() => providers().deleteProvider({ id: field(data, 'id') }));
	return { done: 'provider_deleted' as const };
});

/** The fields a model's form prices it with, in USD per million tokens. */
type PriceFields = {
	price_input: string;
	price_output: string;
	price_cached_input: string;
	price_cache_write: string;
};

/** A model's four prices from a form, in micro-USD per million tokens; the form is refused when one is not a USD amount. */
function pricesOf(data: PriceFields) {
	const inputPrice = usdInputToMicro(field(data, 'price_input'));
	const outputPrice = usdInputToMicro(field(data, 'price_output'));
	const cachedInputPrice = usdInputToMicro(field(data, 'price_cached_input'));
	const cacheWritePrice = usdInputToMicro(field(data, 'price_cache_write'));
	if (inputPrice === null || outputPrice === null || cachedInputPrice === null || cacheWritePrice === null) {
		refuse({ error: 'invalid' });
	}
	return { inputPrice, outputPrice, cachedInputPrice, cacheWritePrice };
}

/** Add a model to provider `createModel.for(providerId)`, priced in USD per million tokens. */
export const createModel = form(
	'unchecked',
	async (data: PriceFields & { id: string; model: string; display_name: string; enabled: boolean }) => {
		const prices = pricesOf(data);
		try {
			await providers().createModel({
				providerId: field(data, 'id'),
				model: field(data, 'model').trim(),
				displayName: field(data, 'display_name').trim(),
				enabled: checked(data, 'enabled'),
				...prices
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'model_created' as const };
	}
);

/** Change the name, state and prices of model `updateModel.for(id)`; its model ID stays. */
export const updateModel = form(
	'unchecked',
	async (data: PriceFields & { id: string; display_name: string; enabled: boolean }) => {
		const prices = pricesOf(data);
		try {
			await providers().updateModel({
				id: field(data, 'id'),
				displayName: field(data, 'display_name').trim(),
				enabled: checked(data, 'enabled'),
				...prices
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'model_updated' as const };
	}
);

/** Delete model `deleteModel.for(id)`. */
export const deleteModel = form('unchecked', async (data: { id: string }) => {
	await attempt(() => providers().deleteModel({ id: field(data, 'id') }));
	return { done: 'model_deleted' as const };
});

/** The memory backend, without its API key. */
export const memoryBackend = query(async () => {
	const memory = await required(settings().getMemoryBackend({}));
	return {
		configured: memory.configured,
		baseUrl: memory.baseUrl,
		bankPrefix: memory.bankPrefix,
		hasApiKey: memory.hasApiKey
	};
});

/**
 * Point memory at a Hindsight server; an empty API key keeps the current
 * one. The key's field starts with `_`, so a refused form never sends it back.
 */
export const setMemoryBackend = form(
	'unchecked',
	async (data: { base_url: string; _api_key: string; bank_prefix: string }) => {
		try {
			await settings().setMemoryBackend({
				baseUrl: field(data, 'base_url').trim(),
				apiKey: optional(data, '_api_key'),
				bankPrefix: field(data, 'bank_prefix').trim()
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'memory' as const };
	}
);

/** Turn memory off; what Hindsight holds stays there. */
export const deleteMemoryBackend = form('unchecked', async () => {
	await attempt(() => settings().deleteMemoryBackend({}));
	return { done: 'memory_deleted' as const };
});

/** The agent's settings; the embedding model's price is in USD per million tokens, as its form takes it. */
export const agentSettings = query(async () => {
	const agent = await required(settings().getAgentSettings({}));
	return {
		systemPrompt: agent.systemPrompt,
		defaultModelId: agent.defaultModelId ?? null,
		maxTurns: agent.maxTurns,
		maxOutputTokens: agent.maxOutputTokens,
		embedding: agent.embedding
			? {
					providerId: agent.embedding.providerId,
					model: agent.embedding.model,
					dimensions: agent.embedding.dimensions ?? null,
					price: microToUsdInput(agent.embedding.inputPrice)
				}
			: null
	};
});

/** The providers an embedding model may come from, by ID and vendor. */
export const embeddingProviders = query(async () => {
	const { providers: list } = await required(providers().listProviders({}));
	return list.map((provider) => ({ id: provider.id, vendor: provider.vendor }));
});

/** The models a run may default to: the enabled ones, and the current default `defaultModelId` whatever its state. */
export const defaultModelChoices = query('unchecked', async (defaultModelId: string | null) => {
	if (defaultModelId !== null && typeof defaultModelId !== 'string') error(400, 'Bad request');
	const { providers: list } = await required(providers().listProviders({}));
	return list.flatMap((provider) =>
		provider.models
			.filter((model) => model.enabled || model.id === defaultModelId)
			.map((model) => ({ id: model.id, label: `${model.displayName} (${provider.vendor})` }))
	);
});

/** A form's whole number field; `null` when it is not one. */
function integerOf<T extends object>(data: T, name: keyof T & string): number | null {
	const text = field(data, name).trim();
	return /^\d{1,9}$/.test(text) ? Number(text) : null;
}

/** The fields of the embedding model in the settings form. */
type EmbeddingFields = {
	embedding_provider_id: string;
	embedding_model: string;
	embedding_dimensions: string;
	embedding_price: string;
};

/** The embedding model of a settings form; `undefined` when no provider is chosen. The form is refused when a field is not valid. */
function embeddingOf(data: EmbeddingFields) {
	const providerId = optional(data, 'embedding_provider_id');
	if (providerId === undefined) return undefined;
	const dimensionsText = field(data, 'embedding_dimensions').trim();
	const dimensions = dimensionsText === '' ? undefined : integerOf(data, 'embedding_dimensions');
	const inputPrice = usdInputToMicro(field(data, 'embedding_price'));
	if (dimensions === null || inputPrice === null) refuse({ error: 'invalid' });
	return { providerId, model: field(data, 'embedding_model').trim(), dimensions, inputPrice };
}

/** Replace the agent's settings; an empty default model is none, and an empty embedding provider is no embedding model. */
export const setAgentSettings = form(
	'unchecked',
	async (
		data: EmbeddingFields & {
			system_prompt: string;
			default_model_id: string;
			max_turns: string;
			max_output_tokens: string;
		}
	) => {
		const maxTurns = integerOf(data, 'max_turns');
		const maxOutputTokens = integerOf(data, 'max_output_tokens');
		if (maxTurns === null || maxOutputTokens === null) refuse({ error: 'invalid' });
		const embedding = embeddingOf(data);
		try {
			await settings().updateAgentSettings({
				systemPrompt: field(data, 'system_prompt').trim(),
				defaultModelId: optional(data, 'default_model_id'),
				maxTurns,
				maxOutputTokens,
				embedding
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'settings' as const };
	}
);
