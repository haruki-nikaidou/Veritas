import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { GroupServiceDefinition } from 'app-protobuf/membership/api/group';
import { JoinRequestServiceDefinition, type JoinRequest } from 'app-protobuf/membership/api/join_request';
import { allowed, attempt, BAD_WINDOW, PAGE_SIZE, required, windowOf } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';

/**
 * Join requests, for the admin console's page deciding them.
 * JoinRequestService checks every call.
 */

const joinRequestService = () => getRequestEvent().locals.grpc.api(JoinRequestServiceDefinition);

function requestView(request: JoinRequest) {
	return {
		memberId: request.memberId,
		name: request.displayName || request.username || request.memberId,
		createdAt: request.createdAt ?? null,
		expiresAt: request.expiresAt ?? null
	};
}

/** The group `groupId` (the page's `?group=`) whose requests the page shows; `null` for every group's. */
export const joinRequestGroup = query('unchecked', async (groupId: string | null) => {
	if (groupId === null) return null;
	if (typeof groupId !== 'string') error(400, 'Bad request');
	const group = await required(getRequestEvent().locals.grpc.api(GroupServiceDefinition).getGroup({ groupId }));
	return { id: group.id, name: group.name };
});

/**
 * The pending requests of the group `groupId`, a page at a time,
 * `pageToken` from the page's `?page=`. Without a group, those of every
 * group that accepts requests and whose requests the member may decide; a
 * group that stopped accepting them is reached from its page.
 */
export const joinRequests = query('unchecked', async (arg: { groupId: string | null; pageToken: string }) => {
	const { groupId, pageToken } = arg ?? {};
	if ((groupId !== null && typeof groupId !== 'string') || typeof pageToken !== 'string') error(400, 'Bad request');
	const service = joinRequestService();
	const page = { pageSize: PAGE_SIZE, pageToken };
	if (groupId) {
		const [group, listed] = await required(
			Promise.all([
				getRequestEvent().locals.grpc.api(GroupServiceDefinition).getGroup({ groupId }),
				service.listGroupJoinRequests({ groupId, page })
			])
		);
		return {
			groups: [{ id: group.id, name: group.name, requests: listed.requests.map(requestView), more: false }],
			nextPage: listed.nextPageToken || null
		};
	}
	const joinable = await required(service.listJoinableGroups({ page }));
	const lists = await Promise.all(
		joinable.groups.map(({ id }) =>
			allowed(service.listGroupJoinRequests({ groupId: id, page: { pageSize: PAGE_SIZE, pageToken: '' } }))
		)
	);
	return {
		groups: joinable.groups.flatMap(({ id, name }, i) => {
			const list = lists[i];
			if (list === null || list.requests.length === 0) return [];
			return [{ id, name, requests: list.requests.map(requestView), more: list.nextPageToken !== '' }];
		}),
		nextPage: joinable.nextPageToken || null
	};
});

/** The hidden fields of a form naming a request: its group and member. */
type RequestData = {
	group_id: string;
	member_id: string;
};

/** The member becomes a direct member of the group within the window; the result names it. */
export const approveJoinRequest = form(
	'unchecked',
	async (data: RequestData & { valid_from: string; valid_until: string }) => {
		const window = windowOf(data) ?? BAD_WINDOW();
		const approved = await attempt(() =>
			joinRequestService().approveJoinRequest({
				groupId: field(data, 'group_id'),
				memberId: field(data, 'member_id'),
				window
			})
		);
		return { approved: approved.displayName || approved.username || approved.memberId };
	}
);

/** Reject a request; the result names its member. */
export const rejectJoinRequest = form('unchecked', async (data: RequestData) => {
	const rejected = await attempt(() =>
		joinRequestService().rejectJoinRequest({ groupId: field(data, 'group_id'), memberId: field(data, 'member_id') })
	);
	return { rejected: rejected.displayName || rejected.username || rejected.memberId };
});
