import { error } from '@sveltejs/kit';
import { getRequestEvent, query } from '$app/server';
import { ProviderServiceDefinition } from 'app-protobuf/ai_agent/api/provider';
import { required } from '#lib/server/admin.js';

/** Prices in micro-USD per million tokens, as decimal strings. */
export type CandidatePrices = {
	inputPrice: string;
	outputPrice: string;
	cachedInputPrice: string;
	cacheWritePrice: string;
};

/** A model a provider lists, as an import offers it. */
export type ModelCandidate = {
	model: string;
	/** rig's catalog name of the model, else the provider's, else the model ID. */
	displayName: string;
	/** `null`: rig's catalog doesn't price the model. */
	prices: CandidatePrices | null;
	deprecated: boolean;
	/** The provider has the model already. */
	added: boolean;
};

/**
 * The models provider `providerId` lists that can call tools, by model ID,
 * asked of the provider itself. ProviderService checks the caller may
 * manage the agent; a provider that can't be reached is an HTTP error.
 */
export const scanModels = query('unchecked', async (providerId: string): Promise<ModelCandidate[]> => {
	if (typeof providerId !== 'string') error(400, 'Bad request');
	const { models } = await required(
		getRequestEvent().locals.grpc.api(ProviderServiceDefinition).scanModels({ providerId })
	);
	return models.map((candidate) => ({
		model: candidate.model,
		displayName: candidate.displayName,
		prices: candidate.prices
			? {
					inputPrice: candidate.prices.inputPrice.toString(),
					outputPrice: candidate.prices.outputPrice.toString(),
					cachedInputPrice: candidate.prices.cachedInputPrice.toString(),
					cacheWritePrice: candidate.prices.cacheWritePrice.toString()
				}
			: null,
		deprecated: candidate.deprecated,
		added: candidate.added
	}));
});
