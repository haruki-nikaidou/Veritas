import { RoleServiceDefinition } from 'app-protobuf/membership/api/role';
import type { Can } from '#lib/books.js';

/**
 * What the signed-in member may do here: `base` opens the application,
 * `control` shows everyone's books and the settings. This only shapes the
 * pages; every RPC proves its own rule.
 */
export async function access(locals: App.Locals): Promise<Can & { base: boolean }> {
	const effective = await locals.grpc
		.api(RoleServiceDefinition)
		.getEffectivePermissions({ subject: { memberId: locals.member.id } });
	const holds = (permission: string) => effective.root || effective.organizationPermissions.includes(permission);
	return { base: holds('bookkeeping.base'), control: holds('bookkeeping.spend_control') };
}
