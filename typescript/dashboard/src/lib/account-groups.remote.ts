import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { GroupServiceDefinition } from 'app-protobuf/membership/api/group';
import { JoinRequestServiceDefinition, JoinRequestState } from 'app-protobuf/membership/api/join_request';
import { RoleServiceDefinition } from 'app-protobuf/membership/api/role';
import { RetryAfter, Status } from 'grpc-client';
import { PAGE_SIZE, required } from '#lib/server/admin.js';
import { field, refuse } from '#lib/server/form.js';
import { statusOf } from '#lib/server/sign-in.js';

/**
 * The signed-in member's own groups and roles, the groups that accept join
 * requests, and the member's own requests.
 */

const STATES = {
	[JoinRequestState.PENDING]: 'pending',
	[JoinRequestState.APPROVED]: 'approved',
	[JoinRequestState.REJECTED]: 'rejected',
	[JoinRequestState.EXPIRED]: 'expired'
} as const satisfies Partial<Record<JoinRequestState, string>>;

/** The signed-in member's ID. */
function self(): string {
	const { member } = getRequestEvent().locals;
	if (member === null) error(401, 'Not signed in');
	return member.id;
}

/** The groups the member is a direct member of. */
export const myMemberships = query(async () => {
	const subject = { memberId: self() };
	const { direct } = await required(
		getRequestEvent().locals.grpc.api(GroupServiceDefinition).listSubjectGroups({ subject })
	);
	return direct.map((membership) => ({
		groupId: membership.groupId,
		groupName: membership.groupName ?? membership.groupId,
		window: membership.window
	}));
});

/** The roles granted to the member, organization-wide and in groups. */
export const myRoles = query(async () => {
	const subject = { memberId: self() };
	const grants = await required(
		getRequestEvent().locals.grpc.api(RoleServiceDefinition).listSubjectGrants({ subject })
	);
	return [
		...grants.organizationGrants.map((grant) => ({
			id: grant.id,
			roleName: grant.roleName ?? grant.roleId,
			where:
				grant.groupId === undefined
					? { kind: 'organization' as const }
					: { kind: 'through' as const, group: grant.groupName ?? grant.groupId },
			window: grant.window
		})),
		...grants.groupGrants.map((grant) => ({
			id: grant.id,
			roleName: grant.roleName ?? grant.roleId,
			where: { kind: 'in' as const, group: grant.groupName ?? grant.groupId },
			window: grant.window
		}))
	];
});

/**
 * A page of the groups that accept join requests, `pageToken` from the
 * page's `?page=`, with the member's own requests: in one query, as whether
 * a group can be asked for depends on them.
 */
export const joining = query('unchecked', async (pageToken: string) => {
	if (typeof pageToken !== 'string') error(400, 'Bad request');
	const memberId = self();
	const joinRequests = getRequestEvent().locals.grpc.api(JoinRequestServiceDefinition);
	const [joinable, mine] = await required(
		Promise.all([
			joinRequests.listJoinableGroups({ page: { pageSize: PAGE_SIZE, pageToken } }),
			joinRequests.listMemberJoinRequests({ memberId, page: { pageSize: PAGE_SIZE, pageToken: '' } })
		])
	);
	return {
		groups: joinable.groups.map(({ id, name, description }) => ({ id, name, description })),
		nextPage: joinable.nextPageToken || null,
		requests: mine.requests.flatMap((request) => {
			const state = STATES[request.state as keyof typeof STATES];
			if (state === undefined) return [];
			return [
				{
					id: request.id,
					groupId: request.groupId,
					groupName: request.groupName,
					state,
					createdAt: request.createdAt ?? null
				}
			];
		})
	};
});

/** Ask to join the group its submit button names in `group_id`; the result names the group. */
export const requestToJoin = form('unchecked', async (data: { group_id: string }) => {
	const wait = new RetryAfter();
	try {
		const submitted = await getRequestEvent()
			.locals.grpc.api(JoinRequestServiceDefinition)
			.submitJoinRequest({ groupId: field(data, 'group_id') }, wait.options);
		return { requested: submitted.groupName };
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
				refuse({ error: 'group_closed' });
			case Status.INVALID_ARGUMENT:
				refuse({ error: 'already_requested' });
			case Status.RESOURCE_EXHAUSTED:
				refuse({ error: 'rate_limited', retryAfter: wait.seconds });
			default:
				throw e;
		}
	}
});
