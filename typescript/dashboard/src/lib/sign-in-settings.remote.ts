import { form, getRequestEvent, query } from '$app/server';
import { AuthMethod } from 'app-protobuf/auth/api/session';
import { SignInSettingsServiceDefinition } from 'app-protobuf/auth/api/sign_in_settings';
import { RoleServiceDefinition, Scope } from 'app-protobuf/membership/api/role';
import { allowed, refusedForm, required } from '#lib/server/admin.js';
import { checked, refuse, values } from '#lib/server/form.js';

/**
 * The organization's sign-in settings, for the admin console's sign-in
 * page: the sign-in policy and session lifetimes. SignInSettingsService
 * checks every call.
 */

/** The methods a policy may list, in the order the page shows them. */
const METHODS = {
	password: AuthMethod.PASSWORD,
	totp: AuthMethod.TOTP,
	recovery_code: AuthMethod.RECOVERY_CODE,
	passkey: AuthMethod.PASSKEY,
	email_code: AuthMethod.EMAIL_CODE,
	magic_link: AuthMethod.MAGIC_LINK,
	upstream: AuthMethod.UPSTREAM
} as const;

type MethodName = keyof typeof METHODS;

const HOUR = 3600;

const settings = () => getRequestEvent().locals.grpc.api(SignInSettingsServiceDefinition);

/**
 * The sign-in policy and session lifetimes. The organization roles to pick
 * for a second factor need `membership.roles.read`: `null` without it.
 */
export const signInSettings = query(async () => {
	const [current, roleList] = await Promise.all([
		required(settings().getSignInSettings({})),
		allowed(getRequestEvent().locals.grpc.api(RoleServiceDefinition).listRoles({}))
	]);
	const policy = current.policy;
	const listed = policy?.methods ?? [];
	const methods = Object.keys(METHODS) as MethodName[];
	return {
		methods,
		policy: {
			permitRootSignIn: policy?.permitRootSignIn ?? false,
			methods: methods.filter((name) => listed.includes(METHODS[name])),
			requireSecondFactor: policy?.requireSecondFactor ?? false,
			secondFactorRoleIds: policy?.secondFactorRoleIds ?? []
		},
		session: {
			idleHours: Math.ceil((current.session?.idleLifetimeSecs ?? 0) / HOUR),
			absoluteHours: Math.ceil((current.session?.absoluteLifetimeSecs ?? 0) / HOUR)
		},
		roles:
			roleList?.roles.filter(({ scope }) => scope === Scope.ORGANIZATION).map(({ id, name }) => ({ id, name })) ?? null
	};
});

/** Replace the sign-in policy. */
export const updateSignInPolicy = form(
	'unchecked',
	async (data: {
		methods: string[];
		require_second_factor: boolean;
		second_factor_role_ids: string[];
		permit_root_sign_in: boolean;
	}) => {
		const names = values(data, 'methods');
		if (!names.every((name) => name in METHODS)) refuse({ error: 'invalid' });
		try {
			await settings().updateSignInPolicy({
				policy: {
					permitRootSignIn: checked(data, 'permit_root_sign_in'),
					methods: names.map((name) => METHODS[name as MethodName]),
					requireSecondFactor: checked(data, 'require_second_factor'),
					secondFactorRoleIds: values(data, 'second_factor_role_ids')
				}
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'policy' as const };
	}
);

/** A form's whole number of hours of at least one, in seconds; `null` when it is not one. */
function hours(value: unknown): number | null {
	return typeof value === 'number' && Number.isInteger(value) && value >= 1 ? value * HOUR : null;
}

/** Replace the session lifetimes, given in hours. */
export const updateSessionLifetimes = form(
	'unchecked',
	async (data: { idle_hours: number; absolute_hours: number }) => {
		const idleLifetimeSecs = hours(data.idle_hours);
		const absoluteLifetimeSecs = hours(data.absolute_hours);
		if (idleLifetimeSecs === null || absoluteLifetimeSecs === null) refuse({ error: 'invalid' });
		try {
			await settings().updateSessionLifetimes({
				session: { idleLifetimeSecs, absoluteLifetimeSecs }
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'sessions' as const };
	}
);
