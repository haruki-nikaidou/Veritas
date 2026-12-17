import { fail } from '@sveltejs/kit';
import { SpendServiceDefinition } from 'app-protobuf/ai_agent/api/spend';
import { ClientError, Status } from 'grpc-client';
import type { FormError } from '#lib/form-error.js';
import { usdInputToMicro } from '#lib/money.js';
import { NO_SUCH_MEMBER, attempt, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

const INVALID = () => fail(400, { error: 'invalid' } satisfies FormError);

/**
 * The default monthly budget and every member with a budget of its own or
 * spending this month, streaming in after the page. Amounts are decimal
 * strings: budgets in micro-USD, spending in nano-USD.
 */
export const load: PageServerLoad = async ({ locals }) => {
	const spend = locals.grpc.api(SpendServiceDefinition);
	// Awaited first: a failure here must not leave the streamed list's rejection unhandled.
	const { monthlyMicroUsd } = await required(spend.getDefaultBudget({}));
	return {
		defaultBudgetMicroUsd: monthlyMicroUsd.toString(),
		members: required(spend.listMemberSpend({})).then(({ members }) =>
			members.map((member) => ({
				memberId: member.memberId,
				name: member.displayName || member.username || member.memberId,
				username: member.username ?? null,
				budgetMicroUsd: member.budgetMicroUsd.toString(),
				budgetOverridden: member.budgetOverridden,
				spentNanoUsd: member.spentNanoUsd.toString()
			}))
		)
	};
};

export const actions = {
	/** The budget of every member without one of its own, in USD. */
	default_budget: async ({ locals, request }) => {
		const monthlyMicroUsd = usdInputToMicro(field(await request.formData(), 'budget'));
		if (monthlyMicroUsd === null) return INVALID();
		try {
			await locals.grpc.api(SpendServiceDefinition).setDefaultBudget({ monthlyMicroUsd });
			return { done: 'default_budget' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Give a listed member a budget of its own. */
	set_budget: async ({ locals, request }) => {
		const data = await request.formData();
		const monthlyMicroUsd = usdInputToMicro(field(data, 'budget'));
		if (monthlyMicroUsd === null) return INVALID();
		try {
			await locals.grpc
				.api(SpendServiceDefinition)
				.setMemberBudget({ memberId: field(data, 'member_id'), monthlyMicroUsd });
			return { done: 'budget_set' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Give the member with a username a budget of its own; NOT_FOUND when no member has it. */
	set_budget_for: async ({ locals, request }) => {
		const data = await request.formData();
		const monthlyMicroUsd = usdInputToMicro(field(data, 'budget'));
		const username = field(data, 'username').trim();
		if (monthlyMicroUsd === null || username === '') return INVALID();
		try {
			await locals.grpc.api(SpendServiceDefinition).setMemberBudget({ username, monthlyMicroUsd });
			return { done: 'budget_set' as const };
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.NOT_FOUND) return NO_SUCH_MEMBER();
			return refusedForm(e);
		}
	},
	/** Put a member back on the default budget. */
	clear_budget: async ({ locals, request }) => {
		const memberId = field(await request.formData(), 'member_id');
		return attempt(async () => {
			await locals.grpc.api(SpendServiceDefinition).clearMemberBudget({ memberId });
			return { done: 'budget_cleared' as const };
		});
	}
} satisfies Actions;
