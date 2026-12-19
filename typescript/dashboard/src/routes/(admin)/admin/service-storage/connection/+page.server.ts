import { error, fail } from '@sveltejs/kit';
import { BackendServiceDefinition } from 'app-protobuf/service_storage/api/backend';
import { ClientError, Status } from 'grpc-client';
import { can } from '#lib/abilities.js';
import type { FormError } from '#lib/form-error.js';
import { m } from '#lib/paraglide/messages.js';
import { optional, refusedForm, required } from '#lib/server/admin.js';
import { field } from '#lib/server/sign-in.js';
import type { Actions, PageServerLoad } from './$types';

/**
 * The bucket members' files are kept in, without its secret key. A member
 * who may not manage storage is refused before the page renders.
 */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { abilities } = await parent();
	if (!can(abilities, 'service_storage.manage')) error(403, m.error_denied());
	const backend = await required(locals.grpc.api(BackendServiceDefinition).getBackend({}));
	return {
		backend: {
			configured: backend.configured,
			endpoint: backend.endpoint,
			region: backend.region,
			bucket: backend.bucket,
			pathStyle: backend.pathStyle,
			accessKeyId: backend.accessKeyId
		}
	};
};

export const actions = {
	/**
	 * Save the bucket once app-server has written, read and deleted a probe
	 * object in it; an empty secret key keeps the stored one.
	 */
	connection: async ({ locals, request }) => {
		const data = await request.formData();
		try {
			await locals.grpc.api(BackendServiceDefinition).setBackend({
				endpoint: field(data, 'endpoint').trim(),
				region: field(data, 'region').trim(),
				bucket: field(data, 'bucket').trim(),
				pathStyle: data.has('path_style'),
				accessKeyId: field(data, 'access_key_id').trim(),
				secretAccessKey: optional(data, 'secret_access_key')
			});
			return { done: 'connection' as const };
		} catch (e) {
			if (e instanceof ClientError && e.code === Status.UNAVAILABLE) {
				return fail(502, { error: 'storage_unreachable' } satisfies FormError);
			}
			return refusedForm(e);
		}
	}
} satisfies Actions;
