import { RoleServiceDefinition } from 'app-protobuf/membership/api/role';

/**
 * What the signed-in member may do here: `base` opens the application,
 * `manage` the settings (the web search backend). This only shapes the
 * pages; every RPC proves its own rule.
 */
export async function access(locals: App.Locals): Promise<{ base: boolean; manage: boolean }> {
	const effective = await locals.grpc
		.api(RoleServiceDefinition)
		.getEffectivePermissions({ subject: { memberId: locals.member.id } });
	const holds = (permission: string) => effective.root || effective.organizationPermissions.includes(permission);
	return { base: holds('ai_agent.use'), manage: holds('ai_agent.manage') };
}
