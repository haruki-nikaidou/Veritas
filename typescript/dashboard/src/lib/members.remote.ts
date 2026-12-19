import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { EnrolmentLinkServiceDefinition } from 'app-protobuf/auth/api/enrolment_link';
import { SessionServiceDefinition } from 'app-protobuf/auth/api/session';
import { GroupServiceDefinition } from 'app-protobuf/membership/api/group';
import { MemberServiceDefinition } from 'app-protobuf/membership/api/member';
import { RoleServiceDefinition } from 'app-protobuf/membership/api/role';
import { allowed, attempt, groupNames, memberLabel, memberStateName, required } from '#lib/server/admin.js';
import { field } from '#lib/server/form.js';

/**
 * A member's page of the admin console: the member, its groups and grants,
 * and what an admin does to it. Each service checks every call.
 */

const memberService = () => getRequestEvent().locals.grpc.api(MemberServiceDefinition);

/** The most grants a member page lists of each kind. */
const GRANTS = { pageSize: 200, pageToken: '' };

/** The member `memberId`. */
export const memberDetails = query('unchecked', async (memberId: string) => {
	if (typeof memberId !== 'string') error(400, 'Bad request');
	const member = await required(memberService().getMember({ memberId }));
	return {
		id: member.id,
		name: memberLabel(member),
		username: member.username ?? null,
		displayName: member.displayName ?? null,
		avatarUrl: member.avatarUrl ?? null,
		birthday: member.birthday ?? null,
		state: memberStateName(member.state),
		createdAt: member.createdAt ?? null,
		deletedAt: member.deletedAt ?? null,
		contactAddresses: member.contactAddresses.map(({ id, address, verified, isPrimary }) => ({
			id,
			address,
			verified,
			isPrimary
		}))
	};
});

/**
 * The groups the member `memberId` is a direct member of and the roles it
 * holds directly, by name. Each part the caller may not read
 * (`PERMISSION_DENIED`) is left out: `null`.
 */
export const memberAccess = query('unchecked', async (memberId: string) => {
	if (typeof memberId !== 'string') error(400, 'Bad request');
	const { grpc } = getRequestEvent().locals;
	const subject = { memberId };
	const roles = grpc.api(RoleServiceDefinition);
	const [memberships, organizationGrants, groupGrants, roleList] = await Promise.all([
		allowed(grpc.api(GroupServiceDefinition).listSubjectGroups({ subject })),
		allowed(roles.listOrganizationGrants({ subject, page: GRANTS })),
		allowed(roles.listGroupGrants({ subject, page: GRANTS })),
		allowed(roles.listRoles({}))
	]);
	const groups = await groupNames(grpc, [
		...(memberships?.direct.map(({ groupId }) => groupId) ?? []),
		...(groupGrants?.grants.map(({ groupId }) => groupId) ?? [])
	]);
	const roleNames = new Map(roleList?.roles.map(({ id, name }) => [id, name]));
	return {
		memberships:
			memberships?.direct.map(({ groupId, window }) => ({
				groupId,
				groupName: groups.get(groupId) ?? groupId,
				window
			})) ?? null,
		organizationGrants:
			organizationGrants?.grants.map(({ id, roleId, window }) => ({
				id,
				roleId,
				roleName: roleNames.get(roleId) ?? roleId,
				window
			})) ?? null,
		groupGrants:
			groupGrants?.grants.map(({ id, roleId, groupId, window }) => ({
				id,
				roleId,
				roleName: roleNames.get(roleId) ?? roleId,
				groupId,
				groupName: groups.get(groupId) ?? groupId,
				window
			})) ?? null
	};
});

/** Suspend the member `suspendMember.for(memberId)`. */
export const suspendMember = form('unchecked', async (data: { id: string }) => {
	await attempt(() => memberService().suspendMember({ memberId: field(data, 'id') }));
	return { done: 'suspended' as const };
});

/** Reinstate the suspended member `reinstateMember.for(memberId)`. */
export const reinstateMember = form('unchecked', async (data: { id: string }) => {
	await attempt(() => memberService().reinstateMember({ memberId: field(data, 'id') }));
	return { done: 'reinstated' as const };
});

/** Sign the member `revokeMemberSessions.for(memberId)` out everywhere; the result counts its sessions. */
export const revokeMemberSessions = form('unchecked', async (data: { id: string }) => {
	const { revoked } = await attempt(() =>
		getRequestEvent()
			.locals.grpc.api(SessionServiceDefinition)
			.revokeMemberSessions({ memberId: field(data, 'id') })
	);
	return { revoked };
});

/**
 * A link for the invited member `issueEnrolmentLink.for(memberId)` to enrol
 * its first credential; shown in this result only.
 */
export const issueEnrolmentLink = form('unchecked', async (data: { id: string }) => {
	const { link, expiresAt } = await attempt(() =>
		getRequestEvent()
			.locals.grpc.api(EnrolmentLinkServiceDefinition)
			.issueEnrolmentLink({ memberId: field(data, 'id') })
	);
	return { link, expiresAt: expiresAt ?? null };
});
