import { form, getRequestEvent, query } from '$app/server';
import { BackendServiceDefinition } from 'app-protobuf/service_storage/api/backend';
import { QuotaServiceDefinition } from 'app-protobuf/service_storage/api/quota';
import { ClientError, Status } from 'grpc-client';
import { gibInputToBytes } from '#lib/bytes.js';
import { NO_SUCH_MEMBER, attempt, refusedForm, required } from '#lib/server/admin.js';
import { checked, field, optional, refuse } from '#lib/server/form.js';

/**
 * Members' file storage, for the admin console's storage pages: its limits
 * and the bucket it is kept in. Sizes are byte counts as decimal strings.
 * QuotaService and BackendService take `service_storage.manage` for every
 * call, so a member without it is refused the pages.
 */

const quota = () => getRequestEvent().locals.grpc.api(QuotaServiceDefinition);

/** The limit of every member without one of its own. */
export const defaultLimit = query(async () => {
	const { limitBytes } = await required(quota().getDefaultLimit({}));
	return limitBytes.toString();
});

/** Every member with a limit of its own or files stored. */
export const memberUsage = query(async () => {
	const { members } = await required(quota().listMemberUsage({}));
	return members.map((member) => ({
		memberId: member.memberId,
		name: member.displayName || member.username || member.memberId,
		username: member.username ?? null,
		limitBytes: member.limitBytes.toString(),
		limitOverridden: member.limitOverridden,
		usedBytes: member.usedBytes.toString()
	}));
});

/** The limit of a form's `limit` field, in GiB; the form is refused when it is not one. */
function limitOf(data: { limit: string }): bigint {
	return gibInputToBytes(field(data, 'limit')) ?? refuse({ error: 'invalid' });
}

/** Set the limit of every member without one of its own. */
export const setDefaultLimit = form('unchecked', async (data: { limit: string }) => {
	const limitBytes = limitOf(data);
	try {
		await quota().setDefaultLimit({ limitBytes });
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'default_limit' as const };
});

/** Give a listed member, `setMemberLimit.for(memberId)`, a limit of its own. */
export const setMemberLimit = form('unchecked', async (data: { id: string; limit: string }) => {
	const limitBytes = limitOf(data);
	try {
		await quota().setMemberLimit({ memberId: field(data, 'id'), limitBytes });
	} catch (e) {
		refusedForm(e);
	}
	return { done: 'limit_set' as const };
});

/** Give the member with a username a limit of its own. */
export const setLimitByUsername = form('unchecked', async (data: { username: string; limit: string }) => {
	const limitBytes = limitOf(data);
	const username = field(data, 'username').trim();
	if (username === '') refuse({ error: 'invalid' });
	try {
		await quota().setMemberLimit({ username, limitBytes });
	} catch (e) {
		if (e instanceof ClientError && e.code === Status.NOT_FOUND) NO_SUCH_MEMBER();
		refusedForm(e);
	}
	return { done: 'limit_set' as const };
});

/** Put a member, `clearMemberLimit.for(memberId)`, back on the default limit. */
export const clearMemberLimit = form('unchecked', async (data: { id: string }) => {
	await attempt(() => quota().clearMemberLimit({ memberId: field(data, 'id') }));
	return { done: 'limit_cleared' as const };
});

/** The bucket members' files are kept in, without its secret key. */
export const storageBackend = query(async () => {
	const reply = await required(getRequestEvent().locals.grpc.api(BackendServiceDefinition).getBackend({}));
	return {
		configured: reply.configured,
		endpoint: reply.endpoint,
		region: reply.region,
		bucket: reply.bucket,
		pathStyle: reply.pathStyle,
		accessKeyId: reply.accessKeyId
	};
});

/**
 * Save the bucket once app-server has written, read and deleted a probe
 * object in it; an empty secret key keeps the stored one. The secret's
 * field starts with `_`, so a refused form never sends it back.
 */
export const setStorageBackend = form(
	'unchecked',
	async (data: {
		endpoint: string;
		region: string;
		bucket: string;
		path_style: boolean;
		access_key_id: string;
		_secret_access_key: string;
	}) => {
		try {
			await getRequestEvent().locals.grpc.api(BackendServiceDefinition).setBackend({
				endpoint: field(data, 'endpoint').trim(),
				region: field(data, 'region').trim(),
				bucket: field(data, 'bucket').trim(),
				pathStyle: checked(data, 'path_style'),
				accessKeyId: field(data, 'access_key_id').trim(),
				secretAccessKey: optional(data, '_secret_access_key')
			});
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.UNAVAILABLE) refuse({ error: 'storage_unreachable' });
			refusedForm(e);
		}
		return { done: 'connection' as const };
	}
);
