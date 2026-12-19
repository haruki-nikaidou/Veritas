import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { GroupServiceDefinition, type Group } from 'app-protobuf/membership/api/group';
import { RoleKind, RoleServiceDefinition, Scope } from 'app-protobuf/membership/api/role';
import type { TreePage } from '#lib/admin.js';
import {
	allowed,
	attempt,
	BAD_WINDOW,
	namedSubject,
	NO_SUCH_MEMBER,
	PAGE_SIZE,
	refused,
	required,
	subjectOf,
	windowOf
} from '#lib/server/admin.js';
import { checked, field, optional } from '#lib/server/form.js';
import { candidate, treePage } from '#lib/server/groups.js';

/**
 * The groups of the admin console: the tree, a group's page and its members
 * and roles tabs. GroupService and RoleService check every call.
 */

const groupService = () => getRequestEvent().locals.grpc.api(GroupServiceDefinition);
const roleService = () => getRequestEvent().locals.grpc.api(RoleServiceDefinition);

/** A query's argument naming a group and a page of a list: `pageToken` from the page's `?page=`. */
type GroupPage = {
	groupId: string;
	pageToken: string;
};

/** `arg` as a {@link GroupPage}; a query called with anything else is a bad request. */
function groupPage(arg: GroupPage): GroupPage {
	const { groupId, pageToken } = arg ?? {};
	if (typeof groupId !== 'string' || typeof pageToken !== 'string') error(400, 'Bad request');
	return { groupId, pageToken };
}

/** A query's argument that is an ID; anything else is a bad request. */
function idOf(id: string): string {
	if (typeof id !== 'string') error(400, 'Bad request');
	return id;
}

/**
 * A page of the groups under `parentId`, or of the top of the tree the
 * member may read when it is `null`: what a tree of groups loads as it
 * opens. GroupService checks every call.
 */
export const groupChildren = query(
	'unchecked',
	async (arg: { parentId: string | null; pageToken: string }): Promise<TreePage> => {
		const { parentId, pageToken } = arg ?? {};
		if ((parentId !== null && typeof parentId !== 'string') || typeof pageToken !== 'string') {
			error(400, 'Bad request');
		}
		return treePage(getRequestEvent().locals, parentId, pageToken);
	}
);

/** Create a group: at the top level, or under `parent_id`; then show it. */
export const createGroup = form(
	'unchecked',
	async (data: { parent_id: string; name: string; slug: string; description: string }) => {
		let created: Group;
		try {
			created = await groupService().createGroup({
				parentId: optional(data, 'parent_id'),
				slug: field(data, 'slug').trim(),
				name: field(data, 'name').trim(),
				description: field(data, 'description').trim()
			});
		} catch (e) {
			refused(e);
		}
		redirect(303, `/admin/groups/${created.id}`);
	}
);

/**
 * A group and the groups above it. A maintainer may read only from the group
 * their role is anchored at down, so the walk up stops at the first group
 * they may not read.
 */
export const groupDetails = query('unchecked', async (id: string) => {
	const groups = groupService();
	const group = await required(groups.getGroup({ groupId: idOf(id) }));
	const ancestors: { id: string; name: string }[] = [];
	for (let parentId = group.parentId; parentId !== undefined; ) {
		const parent = await allowed(groups.getGroup({ groupId: parentId }));
		if (parent === null) break;
		ancestors.unshift({ id: parent.id, name: parent.name });
		parentId = parent.parentId;
	}
	return {
		group: {
			id: group.id,
			name: group.name,
			slug: group.slug,
			description: group.description,
			parentId: group.parentId ?? null,
			acceptsJoinRequests: group.acceptsJoinRequests
		},
		ancestors,
		/** The IDs of the groups above it that the member may read, and its own. */
		path: [...ancestors.map(({ id }) => id), group.id]
	};
});

/** A page of the groups right under a group. */
export const subgroups = query('unchecked', async (arg: GroupPage) => {
	const { groupId, pageToken } = groupPage(arg);
	const listed = await required(
		groupService().listGroups({ parentId: groupId, page: { pageSize: PAGE_SIZE, pageToken } })
	);
	return {
		groups: listed.groups.map(({ id, name, slug }) => ({ id, name, slug })),
		nextPage: listed.nextPageToken || null
	};
});

/** Change the group `updateGroup.for(groupId)`. */
export const updateGroup = form(
	'unchecked',
	async (data: { id: string; name: string; slug: string; description: string; accepts_join_requests: boolean }) => {
		await attempt(() =>
			groupService().updateGroup({
				groupId: field(data, 'id'),
				name: field(data, 'name').trim(),
				slug: field(data, 'slug').trim(),
				description: field(data, 'description').trim(),
				acceptsJoinRequests: checked(data, 'accepts_join_requests')
			})
		);
		return { done: 'updated' as const };
	}
);

/** Move the group `moveGroup.for(groupId)` under `parent_id`; empty moves it to the top level. */
export const moveGroup = form('unchecked', async (data: { id: string; parent_id: string }) => {
	const newParentId = optional(data, 'parent_id');
	await attempt(() => groupService().moveGroup({ groupId: field(data, 'id'), newParentId }));
	return { done: 'moved' as const };
});

/** Delete the group `deleteGroup.for(groupId)`, then show the group above it. */
export const deleteGroup = form('unchecked', async (data: { id: string }) => {
	const groupId = field(data, 'id');
	const groups = groupService();
	let parentId: string | undefined;
	try {
		({ parentId } = await groups.getGroup({ groupId }));
		await groups.deleteGroup({ groupId });
	} catch (e) {
		refused(e);
	}
	redirect(303, parentId === undefined ? '/admin/groups' : `/admin/groups/${parentId}`);
});

/** A page of a group's direct members, with their windows. */
export const groupMembers = query('unchecked', async (arg: GroupPage) => {
	const { groupId, pageToken } = groupPage(arg);
	const listed = await required(
		groupService().listGroupMembers({ groupId, page: { pageSize: PAGE_SIZE, pageToken } })
	);
	return {
		memberships: listed.memberships.map(({ subject, username, displayName, window, createdAt }) => ({
			subject: namedSubject(subject, username, displayName),
			window,
			createdAt: createdAt ?? null
		})),
		nextPage: listed.nextPageToken || null
	};
});

/** The fields of a form naming a group's direct member: hidden, from its row. */
type GroupSubjectData = {
	group_id: string;
	subject_kind: string;
	subject_id: string;
};

/** The window fields of a form. */
type WindowData = {
	valid_from: string;
	valid_until: string;
};

/** Add the member named `username` to the group `addGroupMember.for(groupId)`. */
export const addGroupMember = form('unchecked', async (data: { id: string; username: string } & WindowData) => {
	const groupId = field(data, 'id');
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(async () => {
		const member = await candidate(getRequestEvent().locals, groupId, field(data, 'username'));
		if (member === null) return NO_SUCH_MEMBER();
		await groupService().addGroupMember({ groupId, subject: { memberId: member.memberId }, window });
	});
	return { done: 'added' as const };
});

/** Change the window of a direct member's membership. */
export const setGroupMembershipWindow = form('unchecked', async (data: GroupSubjectData & WindowData) => {
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(() =>
		groupService().setGroupMembershipWindow({ groupId: field(data, 'group_id'), subject: subjectOf(data), window })
	);
	return { done: 'window' as const };
});

/** Remove a direct member from the group. */
export const removeGroupMember = form('unchecked', async (data: GroupSubjectData) => {
	await attempt(() =>
		groupService().removeGroupMember({ groupId: field(data, 'group_id'), subject: subjectOf(data) })
	);
	return { done: 'removed' as const };
});

/**
 * The roles a group's roles tab grants: the group roles grantable in the
 * group, and the organization roles a group may hold. Either is empty
 * when the member may not list it.
 */
export const groupGrantableRoles = query('unchecked', async (id: string) => {
	const roles = roleService();
	const [roleList, grantable] = await Promise.all([
		allowed(roles.listRoles({})),
		allowed(roles.listGrantableGroupRoles({ groupId: idOf(id) }))
	]);
	return {
		groupRoles: grantable?.roles.map(({ id, name }) => ({ id, name })) ?? [],
		// Only a member holds `root` or `secret`; a group never does.
		organizationRoles:
			roleList?.roles
				.filter(
					(role) =>
						role.scope === Scope.ORGANIZATION && role.kind !== RoleKind.ROOT && role.kind !== RoleKind.SECRET
				)
				.map(({ id, name }) => ({ id, name })) ?? []
	};
});

/** A page of the group roles held in a group by its direct members. */
export const groupGrants = query('unchecked', async (arg: GroupPage) => {
	const { groupId, pageToken } = groupPage(arg);
	const listed = await required(roleService().listGroupGrants({ groupId, page: { pageSize: PAGE_SIZE, pageToken } }));
	return {
		grants: listed.grants.map(({ id, roleId, roleName, subject, username, displayName, window }) => ({
			id,
			roleId,
			roleName: roleName ?? roleId,
			subject: namedSubject(subject, username, displayName),
			window
		})),
		nextPage: listed.nextPageToken || null
	};
});

/**
 * A page of the organization roles a group holds for its members, its
 * token from the page's `?org_page=`. They need `membership.roles.read`:
 * `null` without it.
 */
export const groupOrganizationGrants = query('unchecked', async (arg: GroupPage) => {
	const { groupId, pageToken } = groupPage(arg);
	const roles = roleService();
	const [listed, roleList] = await Promise.all([
		allowed(roles.listOrganizationGrants({ groupId, page: { pageSize: PAGE_SIZE, pageToken } })),
		allowed(roles.listRoles({}))
	]);
	if (listed === null) return null;
	const roleNames = new Map(roleList?.roles.map(({ id, name }) => [id, name]));
	return {
		grants: listed.grants.map(({ id, roleId, window }) => ({
			id,
			roleId,
			roleName: roleNames.get(roleId) ?? roleId,
			window
		})),
		nextPage: listed.nextPageToken || null
	};
});

/** Grant a group role in the group `grantGroupRole.for(groupId)` to the direct member named `username`. */
export const grantGroupRole = form(
	'unchecked',
	async (data: { id: string; username: string; role_id: string } & WindowData) => {
		const groupId = field(data, 'id');
		const window = windowOf(data) ?? BAD_WINDOW();
		await attempt(async () => {
			const member = await candidate(getRequestEvent().locals, groupId, field(data, 'username'));
			if (member === null) return NO_SUCH_MEMBER();
			await roleService().grantGroupRole({
				roleId: field(data, 'role_id'),
				groupId,
				subject: { memberId: member.memberId },
				window
			});
		});
		return { done: 'granted' as const };
	}
);

/** Change the window of a group role a direct member holds in the group. */
export const setGroupGrantWindow = form(
	'unchecked',
	async (data: GroupSubjectData & { role_id: string } & WindowData) => {
		const window = windowOf(data) ?? BAD_WINDOW();
		await attempt(() =>
			roleService().setGroupGrantWindow({
				roleId: field(data, 'role_id'),
				groupId: field(data, 'group_id'),
				subject: subjectOf(data),
				window
			})
		);
		return { done: 'window' as const };
	}
);

/** Revoke a group role a direct member holds in the group. */
export const revokeGroupRole = form('unchecked', async (data: GroupSubjectData & { role_id: string }) => {
	await attempt(() =>
		roleService().revokeGroupRole({
			roleId: field(data, 'role_id'),
			groupId: field(data, 'group_id'),
			subject: subjectOf(data)
		})
	);
	return { done: 'revoked' as const };
});

/**
 * Grant an organization role to the group `grantGroupOrganizationRole.for(groupId)`,
 * reaching its members and those of the groups under it.
 */
export const grantGroupOrganizationRole = form(
	'unchecked',
	async (data: { id: string; role_id: string } & WindowData) => {
		const window = windowOf(data) ?? BAD_WINDOW();
		await attempt(() =>
			roleService().grantOrganizationRole({ roleId: field(data, 'role_id'), groupId: field(data, 'id'), window })
		);
		return { done: 'granted' as const };
	}
);

/** The hidden fields of a form naming an organization role a group holds. */
type GroupRoleData = {
	group_id: string;
	role_id: string;
};

/** Change the window of an organization role the group holds. */
export const setGroupOrganizationGrantWindow = form('unchecked', async (data: GroupRoleData & WindowData) => {
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(() =>
		roleService().setOrganizationGrantWindow({
			roleId: field(data, 'role_id'),
			groupId: field(data, 'group_id'),
			window
		})
	);
	return { done: 'window' as const };
});

/** Revoke an organization role the group holds. */
export const revokeGroupOrganizationRole = form('unchecked', async (data: GroupRoleData) => {
	await attempt(() =>
		roleService().revokeOrganizationRole({ roleId: field(data, 'role_id'), groupId: field(data, 'group_id') })
	);
	return { done: 'revoked' as const };
});
