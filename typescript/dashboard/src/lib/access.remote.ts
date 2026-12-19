import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ApplicationServiceDefinition } from 'app-protobuf/connection/api/application';
import { AccessRuleServiceDefinition } from 'app-protobuf/membership/api/access_rule';
import { RoleServiceDefinition } from 'app-protobuf/membership/api/role';
import { allowed, attempt, groupNames, required, subjectViews } from '#lib/server/admin.js';
import { checked, field, values } from '#lib/server/form.js';
import { scopeName } from '#lib/server/roles.js';

/** The resource kind of an application (`connection::services::APPLICATION_RESOURCE_KIND`). */
const APPLICATION = 'connection.application';

/**
 * Application `id` and who may use it. The roles to choose from need
 * `membership.roles.read`: `null` without it.
 */
export const applicationAccess = query('unchecked', async (id: string) => {
	if (typeof id !== 'string') error(400, 'Bad request');
	const { locals } = getRequestEvent();
	const resource = { kind: APPLICATION, id };
	const [application, rule, roleList] = await Promise.all([
		required(locals.grpc.api(ApplicationServiceDefinition).getApplication({ id })),
		required(locals.grpc.api(AccessRuleServiceDefinition).getAccessRule({ resource })),
		allowed(locals.grpc.api(RoleServiceDefinition).listRoles({}))
	]);
	const [groups, [owner]] = await Promise.all([
		groupNames(locals.grpc, rule.groupIds),
		subjectViews(locals.grpc, [rule.owner])
	]);
	return {
		application: { id: application.id, name: application.name },
		rule: {
			owner,
			everyone: rule.everyone,
			groups: rule.groupIds.map((id) => ({ id, name: groups.get(id) ?? id })),
			roleIds: rule.roleIds,
			updatedAt: rule.updatedAt ?? null
		},
		roles: roleList?.roles.map(({ id, name, scope }) => ({ id, name, scope: scopeName(scope) })) ?? null
	};
});

/** Replace whom the rule of application `setApplicationAccess.for(id)` admits besides the owner. */
export const setApplicationAccess = form(
	'unchecked',
	async (data: { id: string; everyone: boolean; group_ids: string[]; role_ids: string[] }) => {
		await attempt(() =>
			getRequestEvent()
				.locals.grpc.api(AccessRuleServiceDefinition)
				.setAccessRule({
					resource: { kind: APPLICATION, id: field(data, 'id') },
					everyone: checked(data, 'everyone'),
					groupIds: values(data, 'group_ids'),
					roleIds: values(data, 'role_ids')
				})
		);
		return { done: 'saved' as const };
	}
);
