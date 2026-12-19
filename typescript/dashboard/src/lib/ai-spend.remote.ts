import { form, getRequestEvent, query } from '$app/server';
import { SpendServiceDefinition } from 'app-protobuf/ai_agent/api/spend';
import { ClientError, Status } from 'grpc-client';
import { usdInputToMicro } from '#lib/money.js';
import { NO_SUCH_MEMBER, attempt, refusedForm, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';

/**
 * Members' monthly AI agent budgets, for the admin console's spending page.
 * Amounts are decimal strings: budgets in micro-USD, spending in nano-USD.
 * SpendService takes `ai_agent.spend_control` for every call.
 */

const spend = () => getRequestEvent().locals.grpc.api(SpendServiceDefinition);

/** The budget of every member without one of its own, in micro-USD. */
export const defaultBudget = query(async () => {
	const { monthlyMicroUsd } = await required(spend().getDefaultBudget({}));
	return monthlyMicroUsd.toString();
});

/** Every member with a budget of its own or spending this month. */
export const memberSpend = query(async () => {
	const { members } = await required(spend().listMemberSpend({}));
	return members.map((member) => ({
		memberId: member.memberId,
		name: member.displayName || member.username || member.memberId,
		username: member.username ?? null,
		budgetMicroUsd: member.budgetMicroUsd.toString(),
		budgetOverridden: member.budgetOverridden,
		spentNanoUsd: member.spentNanoUsd.toString()
	}));
});

/** The budget of a form's `budget` field, in micro-USD; the form is refused when it is not a USD amount. */
function budgetOf(data: { budget: string }): bigint {
	return usdInputToMicro(field(data, 'budget')) ?? refuse({ error: 'invalid' });
}

/** Set the budget of every member without one of its own, in USD. */
export const setDefaultBudget = form('unchecked', async (data: { budget: string }) => {
	const monthlyMicroUsd = budgetOf(data);
	try {
		await spend().setDefaultBudget({ monthlyMicroUsd });
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'default_budget' as const };
});

/** Give a listed member, `setMemberBudget.for(memberId)`, a budget of its own. */
export const setMemberBudget = form('unchecked', async (data: { id: string; budget: string }) => {
	const monthlyMicroUsd = budgetOf(data);
	try {
		await spend().setMemberBudget({ memberId: field(data, 'id'), monthlyMicroUsd });
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'budget_set' as const };
});

/** Give the member with a username a budget of its own; NOT_FOUND when no member has it. */
export const setBudgetByUsername = form('unchecked', async (data: { username: string; budget: string }) => {
	const monthlyMicroUsd = budgetOf(data);
	const username = field(data, 'username').trim();
	if (username === '') refuse({ error: 'invalid' });
	try {
		await spend().setMemberBudget({ username, monthlyMicroUsd });
	} catch (e) {
		if (e instanceof ClientError && e.code === Status.NOT_FOUND) NO_SUCH_MEMBER();
		refusedForm(e);
	}
	return { done: 'budget_set' as const };
});

/** Put a member, `clearMemberBudget.for(memberId)`, back on the default budget. */
export const clearMemberBudget = form('unchecked', async (data: { id: string }) => {
	await attempt(() => spend().clearMemberBudget({ memberId: field(data, 'id') }));
	return { done: 'budget_cleared' as const };
});
