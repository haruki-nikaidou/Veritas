import { form, getRequestEvent, query } from '$app/server';
import {
	MailServiceDefinition,
	MailTransportMode,
	SmtpTlsMode,
	type SmtpLogin
} from 'app-protobuf/notification/api/mail';
import { ClientError, Status } from 'grpc-client';
import { attempt, refused, required } from '#lib/server/admin.js';
import { checked, field, optional, refuse } from '#lib/server/form.js';

/**
 * Outgoing mail, for the admin console's mail page: the transport, which
 * sender notices go out as, and the senders. MailService checks every call.
 */

type ModeName = 'mocked' | 'smtp';
type TlsName = 'starttls' | 'implicit_tls' | 'plaintext';

const MODES: Record<ModeName, MailTransportMode> = {
	mocked: MailTransportMode.MOCKED,
	smtp: MailTransportMode.SMTP
};

const TLS_MODES: Record<TlsName, SmtpTlsMode> = {
	starttls: SmtpTlsMode.STARTTLS,
	implicit_tls: SmtpTlsMode.IMPLICIT_TLS,
	plaintext: SmtpTlsMode.PLAINTEXT
};

const mail = () => getRequestEvent().locals.grpc.api(MailServiceDefinition);

/** The name of `value` in `names`; `null` for one the page doesn't know. */
function nameOf<N extends string, V>(names: Record<N, V>, value: V): N | null {
	return (Object.keys(names) as N[]).find((name) => names[name] === value) ?? null;
}

/** The value a form's field `key` names in `names`; `undefined` for anything else. */
function valueOf<N extends string, V>(names: Record<N, V>, key: string): V | undefined {
	return Object.hasOwn(names, key) ? names[key as N] : undefined;
}

/**
 * Refuse storing a sender's login: app-server can't encrypt it (INTERNAL)
 * without `MAILER_SECRET_KEY`.
 */
function loginRefused(e: unknown): never {
	if (e instanceof ClientError && e.code === Status.INTERNAL) refuse({ error: 'no_login_key' });
	refused(e);
}

/**
 * The login a form's `username` and `_password` give; `undefined` without a
 * username. The password's field starts with `_`, so a refused form never
 * sends it back.
 */
function loginOf(data: { username: string; _password: string }): SmtpLogin | undefined {
	const username = field(data, 'username').trim();
	return username === '' ? undefined : { username, password: field(data, '_password') };
}

/** The fields of a sender's form. */
type SenderData = {
	name: string;
	address: string;
	host: string;
	port: number;
	tls_mode: string;
	remark: string;
};

/** A sender's settings from its form; refused when the port or TLS mode is not one. */
function senderOf(data: SenderData) {
	const port: unknown = data.port;
	const tlsMode = valueOf(TLS_MODES, field(data, 'tls_mode'));
	if (typeof port !== 'number' || !Number.isInteger(port) || port < 1 || port > 65535 || tlsMode === undefined) {
		refuse({ error: 'invalid' });
	}
	return {
		name: field(data, 'name').trim(),
		address: field(data, 'address').trim(),
		host: field(data, 'host').trim(),
		port,
		tlsMode,
		remark: field(data, 'remark').trim()
	};
}

/** The transport, which sender notices go out as, and whether logins can be stored. */
export const mailSettings = query(async () => {
	const settings = await required(mail().getMailSettings({}));
	return {
		mode: nameOf(MODES, settings.mode),
		noticeSender: settings.noticeSender ?? null,
		secretKeySet: settings.secretKeySet
	};
});

/** Every sender. */
export const mailSenders = query(async () => {
	const { senders } = await required(mail().listMailSenders({}));
	return senders.map((sender) => ({
		id: sender.id,
		name: sender.name,
		address: sender.address,
		host: sender.host,
		port: sender.port,
		tlsMode: nameOf(TLS_MODES, sender.tlsMode),
		remark: sender.remark,
		hasLogin: sender.hasLogin,
		enabled: sender.enabled,
		sendsNotices: sender.sendsNotices
	}));
});

/** The transport mode, and the sender notices go out as (empty: none). */
export const updateMailSettings = form('unchecked', async (data: { mode: string; notice_sender: string }) => {
	const mode = valueOf(MODES, field(data, 'mode'));
	if (mode === undefined) refuse({ error: 'invalid' });
	await attempt(() =>
		mail().updateMailSettings({
			mode,
			noticeSender: optional(data, 'notice_sender')
		})
	);
	return { done: 'saved' as const };
});

/** Add a sender, with its login when the form gives a username. */
export const createMailSender = form(
	'unchecked',
	async (
		data: SenderData & {
			username: string;
			_password: string;
			enabled: boolean;
		}
	) => {
		const sender = senderOf(data);
		try {
			await mail().createMailSender({
				...sender,
				login: loginOf(data),
				enabled: checked(data, 'enabled')
			});
		} catch (e) {
			loginRefused(e);
		}
		return { done: 'created' as const };
	}
);

/** Change a sender, `updateMailSender.for(senderId)`; its login stays. */
export const updateMailSender = form('unchecked', async (data: SenderData & { id: string }) => {
	const sender = senderOf(data);
	await attempt(() => mail().updateMailSender({ id: field(data, 'id'), ...sender }));
	return { done: 'updated' as const };
});

/** Enable the sender `setMailSenderEnabled.for(senderId)` when `enabled` is `true`, else disable it. */
export const setMailSenderEnabled = form('unchecked', async (data: { id: string; enabled: string }) => {
	const enabled = field(data, 'enabled') === 'true';
	await attempt(() => mail().setMailSenderEnabled({ id: field(data, 'id'), enabled }));
	return { done: enabled ? ('enabled' as const) : ('disabled' as const) };
});

/** Set the login of the sender `setMailSenderLogin.for(senderId)`. */
export const setMailSenderLogin = form(
	'unchecked',
	async (data: { id: string; username: string; _password: string }) => {
		try {
			await mail().setMailSenderLogin({
				id: field(data, 'id'),
				login: loginOf(data)
			});
		} catch (e) {
			loginRefused(e);
		}
		return { done: 'login' as const };
	}
);

/** Remove the login of the sender `removeMailSenderLogin.for(senderId)`. */
export const removeMailSenderLogin = form('unchecked', async (data: { id: string }) => {
	try {
		await mail().setMailSenderLogin({
			id: field(data, 'id'),
			login: undefined
		});
	} catch (e) {
		loginRefused(e);
	}
	return { done: 'login' as const };
});

/** One message through the sender `testMailSender.for(senderId)` now, and what its relay answered. */
export const testMailSender = form('unchecked', async (data: { id: string; to_address: string }) => {
	const { accepted, reply } = await attempt(() =>
		mail().sendTestEmail({
			senderId: field(data, 'id'),
			toAddress: field(data, 'to_address').trim()
		})
	);
	return { tested: { accepted, reply } };
});
