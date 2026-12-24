import { error } from '@sveltejs/kit';
import { SpendServiceDefinition } from 'app-protobuf/ai_agent/api/spend';
import { PortalServiceDefinition } from 'app-protobuf/connection/api/portal';
import { QuotaServiceDefinition } from 'app-protobuf/service_storage/api/quota';
import { can } from '#lib/abilities.js';
import { allowed, required } from '#lib/server/admin.js';
import type { PageServerLoad } from './$types';

/**
 * The home page: the applications the member may open; for a member who
 * may use AI applications, this month's AI usage (`null` otherwise); and the
 * member's storage, `null` unless it has a limit above zero or something
 * stored. All stream in after the page; amounts are decimal strings of
 * app-server's integers.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	if (locals.member === null) error(401, 'Not signed in');
	const { abilities } = await parent();
	return {
		// No icons: the CSP blocks external images.
		applications: required(locals.grpc.api(PortalServiceDefinition).listLaunchableApplications({})).then(
			({ applications }) => applications.map(({ id, name, launchUrl }) => ({ id, name, launchUrl: launchUrl ?? null }))
		),
		usage: can(abilities, 'ai_agent.use')
			? allowed(locals.grpc.api(SpendServiceDefinition).getUsageSummary({})).then((summary) =>
					summary === null
						? null
						: {
								budgetMicroUsd: summary.budgetMicroUsd.toString(),
								spentNanoUsd: summary.spentNanoUsd.toString(),
								periodStart: summary.periodStart ?? null,
								models: summary.models.map((usage) => ({
									provider: usage.provider,
									model: usage.model,
									requests: usage.requests.toString(),
									cachedInputTokens: usage.cachedInputTokens.toString(),
									cacheWriteTokens: usage.cacheWriteTokens.toString(),
									inputTokens: usage.inputTokens.toString(),
									outputTokens: usage.outputTokens.toString(),
									costNanoUsd: usage.costNanoUsd.toString()
								}))
							}
				)
			: null,
		storage: allowed(locals.grpc.api(QuotaServiceDefinition).getUsageSummary({})).then((summary) =>
			summary === null || (summary.limitBytes === 0n && summary.usedBytes === 0n)
				? null
				: {
						limitBytes: summary.limitBytes.toString(),
						usedBytes: summary.usedBytes.toString(),
						scopes: summary.scopes.map((scope) => ({ scope: scope.scope, bytes: scope.bytes.toString() }))
					}
		)
	};
};
