import { error } from '@sveltejs/kit';
import { getRequestEvent, query } from '$app/server';
import { MemberServiceDefinition } from 'app-protobuf/membership/api/member';
import { ServiceAccountServiceDefinition } from 'app-protobuf/membership/api/service_account';
import type { MemberStateName } from '#lib/admin.js';
import { allowed, memberLabel, memberStateName } from '#lib/server/admin.js';

/**
 * What a username field suggests as it is typed in: the members, or the
 * service accounts, whose username starts with the search or whose display
 * name holds it, through the directory's own list calls. `null` when the
 * caller may not read the directory: the field then takes the username as
 * typed, and the form's own call looks it up.
 */

/** An account a username field offers. */
export interface UsernameSuggestion {
	id: string;
	username: string;
	name: string;
	avatarUrl: string | null;
	/** A member's state; `null` for a service account. */
	state: MemberStateName | null;
}

/** The first page of matches: a field shows a few, and narrows as more is typed. */
const FIRST_PAGE = { pageSize: 20, pageToken: '' };

/** The search a field sent, without the spaces around it. */
function searchOf(search: unknown): string {
	if (typeof search !== 'string') error(400, 'Bad request');
	return search.trim();
}

/** The members matching `search` that have a username. */
export const memberSuggestions = query('unchecked', async (search: string) => {
	const listed = await allowed(
		getRequestEvent()
			.locals.grpc.api(MemberServiceDefinition)
			.listMembers({ query: searchOf(search), page: FIRST_PAGE })
	);
	return (
		listed?.members.flatMap((member): UsernameSuggestion[] =>
			member.username === undefined
				? []
				: [
						{
							id: member.id,
							username: member.username,
							name: memberLabel(member),
							avatarUrl: member.avatarUrl ?? null,
							state: memberStateName(member.state)
						}
					]
		) ?? null
	);
});

/** The service accounts matching `search`. */
export const serviceAccountSuggestions = query('unchecked', async (search: string) => {
	const listed = await allowed(
		getRequestEvent()
			.locals.grpc.api(ServiceAccountServiceDefinition)
			.listServiceAccounts({ query: searchOf(search), page: FIRST_PAGE })
	);
	return (
		listed?.serviceAccounts.map(
			(account): UsernameSuggestion => ({
				id: account.id,
				username: account.username,
				name: account.displayName || account.username,
				avatarUrl: null,
				state: null
			})
		) ?? null
	);
});
