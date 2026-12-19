import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ProviderServiceDefinition } from 'app-protobuf/ai_agent/api/provider';
import { ClientError, Status } from 'grpc-client';
import { refusedForm, required } from '#lib/server/admin.js';
import { checked, field, refuse, values } from '#lib/server/form.js';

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

/**
 * Add the checked models provider `importModels.for(providerId)` lists,
 * each named the prefix (kept as entered) followed by its name; one rig's
 * catalog doesn't price is added disabled.
 */
export const importModels = form(
	'unchecked',
	async (data: { id: string; models: string[]; display_name_prefix: string; enabled: boolean }) => {
		try {
			const { models } = await getRequestEvent()
				.locals.grpc.api(ProviderServiceDefinition)
				.importModels({
					providerId: field(data, 'id'),
					models: values(data, 'models'),
					displayNamePrefix: field(data, 'display_name_prefix'),
					enabled: checked(data, 'enabled')
				});
			return { done: 'models_imported' as const, count: models.length };
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.UNAVAILABLE) refuse({ error: 'unavailable' });
			refusedForm(e);
		}
	}
);
