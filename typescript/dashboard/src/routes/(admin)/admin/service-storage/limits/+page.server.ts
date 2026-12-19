import { error, fail } from '@sveltejs/kit';
import { QuotaServiceDefinition } from 'app-protobuf/service_storage/api/quota';
import { ClientError, Status } from 'grpc-client';
import { can } from '#lib/abilities.js';
import { gibInputToBytes } from '#lib/bytes.js';
import type { FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { NO_SUCH_MEMBER, attempt, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

const INVALID = () => fail(400, { error: 'invalid' } satisfies FormError);

/**
 * The default storage limit and every member with a limit of its own or
 * files stored, streaming in after the page. Sizes are byte counts as
 * decimal strings. A member who may not manage storage is refused before
 * the page renders.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'service_storage.manage')) error(403, m.error_denied());
	const quota = locals.grpc.api(QuotaServiceDefinition);
	// Awaited first: a failure here must not leave the streamed list's rejection unhandled.
	const { limitBytes } = await required(quota.getDefaultLimit({}));
	return {
		defaultLimitBytes: limitBytes.toString(),
		members: required(quota.listMemberUsage({})).then(({ members }) =>
			members.map((member) => ({
				memberId: member.memberId,
				name: member.displayName || member.username || member.memberId,
				username: member.username ?? null,
				limitBytes: member.limitBytes.toString(),
				limitOverridden: member.limitOverridden,
				usedBytes: member.usedBytes.toString()
			}))
		)
	};
};

export const actions = {
	/** The limit of every member without one of its own, in GiB. */
	default_limit: async ({ locals, request }) => {
		const limitBytes = gibInputToBytes(field(await request.formData(), 'limit'));
		if (limitBytes === null) return INVALID();
		try {
			await locals.grpc.api(QuotaServiceDefinition).setDefaultLimit({ limitBytes });
			return { done: 'default_limit' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Give a listed member a limit of its own. */
	set_limit: async ({ locals, request }) => {
		const data = await request.formData();
		const limitBytes = gibInputToBytes(field(data, 'limit'));
		if (limitBytes === null) return INVALID();
		try {
			await locals.grpc.api(QuotaServiceDefinition).setMemberLimit({ memberId: field(data, 'member_id'), limitBytes });
			return { done: 'limit_set' as const };
		} catch (e) {
			return refusedForm(e);
		}
	},
	/** Give the member with a username a limit of its own; NOT_FOUND when no member has it. */
	set_limit_for: async ({ locals, request }) => {
		const data = await request.formData();
		const limitBytes = gibInputToBytes(field(data, 'limit'));
		const username = field(data, 'username').trim();
		if (limitBytes === null || username === '') return INVALID();
		try {
			await locals.grpc.api(QuotaServiceDefinition).setMemberLimit({ username, limitBytes });
			return { done: 'limit_set' as const };
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.NOT_FOUND) return NO_SUCH_MEMBER();
			return refusedForm(e);
		}
	},
	/** Put a member back on the default limit. */
	clear_limit: async ({ locals, request }) => {
		const memberId = field(await request.formData(), 'member_id');
		return attempt(async () => {
			await locals.grpc.api(QuotaServiceDefinition).clearMemberLimit({ memberId });
			return { done: 'limit_cleared' as const };
		});
	}
} satisfies Actions;
