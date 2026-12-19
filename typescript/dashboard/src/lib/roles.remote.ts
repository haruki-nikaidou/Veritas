import { error, redirect } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import type { Subject } from 'app-protobuf/membership/api/common';
import { RoleKind, RoleServiceDefinition, type Role } from 'app-protobuf/membership/api/role';
import {
	allowed,
	attempt,
	BAD_WINDOW,
	groupNames,
	memberByUsername,
	NO_SUCH_MEMBER,
	NO_SUCH_SERVICE_ACCOUNT,
	PAGE_SIZE,
	refused,
	required,
	serviceAccountByUsername,
	subjectOf,
	subjectViews,
	windowOf
} from '#lib/server/admin.js';
import { field, refuse, values } from '#lib/server/form.js';
import { grants, SCOPES, scopeName, type ScopeName } from '#lib/server/roles.js';

/**
 * Roles, for the admin console's role pages: the permission matrix, a role
 * and who holds it. RoleService checks every call.
 */

const roleService = () => getRequestEvent().locals.grpc.api(RoleServiceDefinition);

/** The permission matrix of each scope: its permissions down, its roles across. */
export const roleMatrices = query(async () => {
	const roles = roleService();
	const [{ permissions }, { roles: roleList }] = await Promise.all([
		required(roles.listPermissions({})),
		required(roles.listRoles({}))
	]);
	return (Object.keys(SCOPES) as ScopeName[]).map((scope) => {
		const scoped = permissions.filter((permission) => scopeName(permission.scope) === scope);
		return {
			scope,
			permissions: scoped.map(({ name, description }) => ({ name, description })),
			roles: roleList
				.filter((role) => scopeName(role.scope) === scope)
				.map((role) => ({
					id: role.id,
					name: role.name,
					builtIn: role.kind !== RoleKind.CUSTOM,
					grants: scoped.map((permission) => grants(role, permission))
				}))
		};
	});
});

/** Create a custom role without permissions; its page, shown next, picks them. */
export const createRole = form('unchecked', async (data: { scope: string; name: string; description: string }) => {
	const scope = SCOPES[field(data, 'scope') as ScopeName] ?? SCOPES.organization;
	let created: Role;
	try {
		created = await roleService().createRole({
			scope,
			name: field(data, 'name').trim(),
			description: field(data, 'description').trim(),
			permissions: []
		});
	} catch (e) {
		refused(e);
	}
	redirect(303, `/admin/roles/${created.id}`);
});

/** The role `roleId` and the permissions of its scope. */
export const roleDetails = query('unchecked', async (roleId: string) => {
	if (typeof roleId !== 'string') error(400, 'Bad request');
	const roles = roleService();
	const [role, { permissions }] = await Promise.all([
		required(roles.getRole({ roleId })),
		required(roles.listPermissions({}))
	]);
	return {
		role: {
			id: role.id,
			name: role.name,
			description: role.description,
			scope: scopeName(role.scope),
			editable: role.kind === RoleKind.CUSTOM,
			/** Held only by members, and without an end: `root` and `secret`. */
			privileged: role.kind === RoleKind.ROOT || role.kind === RoleKind.SECRET,
			permissions: role.permissions
		},
		permissions: permissions
			.filter((permission) => permission.scope === role.scope)
			.map(({ name, description }) => ({ name, description }))
	};
});

/**
 * A page of who holds the organization role `roleId`, `pageToken` from the
 * page's `?page=`; `null` when the member may not read it. Group roles are
 * held in groups: each group's page lists them.
 */
export const roleHolders = query('unchecked', async (arg: { roleId: string; pageToken: string }) => {
	const { roleId, pageToken } = arg ?? {};
	if (typeof roleId !== 'string' || typeof pageToken !== 'string') error(400, 'Bad request');
	const { grpc } = getRequestEvent().locals;
	const listed = await allowed(roleService().listOrganizationGrants({ roleId, page: { pageSize: PAGE_SIZE, pageToken } }));
	if (listed === null) return null;
	const [subjects, groups] = await Promise.all([
		subjectViews(
			grpc,
			listed.grants.map(({ subject }) => subject)
		),
		groupNames(
			grpc,
			listed.grants.flatMap(({ groupId }) => groupId ?? [])
		)
	]);
	return {
		grants: listed.grants.map(({ id, groupId, window }, i) => ({
			id,
			holder:
				groupId === undefined
					? subjects[i]
					: { kind: 'group' as const, id: groupId, name: groups.get(groupId) ?? groupId },
			window
		})),
		nextPage: listed.nextPageToken || null
	};
});

/** Change the role `updateRole.for(roleId)`: its name, description and permissions. */
export const updateRole = form(
	'unchecked',
	async (data: { id: string; name: string; description: string; permissions: string[] }) => {
		await attempt(() =>
			roleService().updateRole({
				roleId: field(data, 'id'),
				name: field(data, 'name').trim(),
				description: field(data, 'description').trim(),
				permissions: values(data, 'permissions')
			})
		);
		return { done: 'updated' as const };
	}
);

/** Delete the role `deleteRole.for(roleId)`, then show the roles. */
export const deleteRole = form('unchecked', async (data: { id: string }) => {
	try {
		await roleService().deleteRole({ roleId: field(data, 'id') });
	} catch (e) {
		refused(e);
	}
	redirect(303, '/admin/roles');
});

/** The window fields of a form. */
type WindowData = {
	valid_from: string;
	valid_until: string;
};

/** Grant the role `grantRoleToMember.for(roleId)` to the member named `username`. */
export const grantRoleToMember = form('unchecked', async (data: { id: string; username: string } & WindowData) => {
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(async () => {
		const { grpc } = getRequestEvent().locals;
		const member = await memberByUsername(grpc, field(data, 'username'));
		if (member === null) return NO_SUCH_MEMBER();
		await roleService().grantOrganizationRole({ roleId: field(data, 'id'), subject: { memberId: member.id }, window });
	});
	return { done: 'granted' as const };
});

/** Grant the role `grantRoleToServiceAccount.for(roleId)` to the service account named `username`. */
export const grantRoleToServiceAccount = form(
	'unchecked',
	async (data: { id: string; username: string } & WindowData) => {
		const window = windowOf(data) ?? BAD_WINDOW();
		await attempt(async () => {
			const { grpc } = getRequestEvent().locals;
			const account = await serviceAccountByUsername(grpc, field(data, 'username'));
			if (account === null) return NO_SUCH_SERVICE_ACCOUNT();
			await roleService().grantOrganizationRole({
				roleId: field(data, 'id'),
				subject: { serviceAccountId: account.id },
				window
			});
		});
		return { done: 'granted' as const };
	}
);

/**
 * Grant the role `grantRoleToGroup.for(roleId)` to the group `group_id`,
 * reaching its members and those of the groups under it.
 */
export const grantRoleToGroup = form('unchecked', async (data: { id: string; group_id: string } & WindowData) => {
	const groupId = field(data, 'group_id');
	if (groupId === '') refuse({ error: 'invalid' });
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(() => roleService().grantOrganizationRole({ roleId: field(data, 'id'), groupId, window }));
	return { done: 'granted' as const };
});

/** The hidden fields of a form naming a holder of a role: a group, or a subject. */
type HolderData = {
	role_id: string;
	subject_kind: string;
	subject_id: string;
};

/** The holder a form's `subject_kind` and `subject_id` name: a group, or a subject. */
function holderOf(data: HolderData): { groupId: string } | { subject: Subject } {
	return field(data, 'subject_kind') === 'group' ? { groupId: field(data, 'subject_id') } : { subject: subjectOf(data) };
}

/** Change the window of a holder's grant of the role `role_id`. */
export const setRoleGrantWindow = form('unchecked', async (data: HolderData & WindowData) => {
	const window = windowOf(data) ?? BAD_WINDOW();
	await attempt(() =>
		roleService().setOrganizationGrantWindow({ roleId: field(data, 'role_id'), ...holderOf(data), window })
	);
	return { done: 'window' as const };
});

/** Revoke the role `role_id` from a holder. */
export const revokeRoleGrant = form('unchecked', async (data: HolderData) => {
	await attempt(() => roleService().revokeOrganizationRole({ roleId: field(data, 'role_id'), ...holderOf(data) }));
	return { done: 'revoked' as const };
});
