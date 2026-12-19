import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { ContactVerificationServiceDefinition } from 'app-protobuf/auth/api/contact_verification';
import { MemberServiceDefinition } from 'app-protobuf/membership/api/member';
import { ClientError, RetryAfter, Status } from 'grpc-client';
import { refused, refusedForm, required } from '#lib/server/admin.js';
import { field, optional, refuse } from '#lib/server/form.js';
import { statusOf } from '#lib/server/sign-in.js';
import { guarded } from '#lib/server/step-up.js';

/**
 * The signed-in member's own account: its profile, its username and its
 * contact addresses. Changing any of them needs a recent authentication.
 */

/** The signed-in member's ID. */
function self(): string {
	const { member } = getRequestEvent().locals;
	if (member === null) error(401, 'Not signed in');
	return member.id;
}

const members = () => getRequestEvent().locals.grpc.api(MemberServiceDefinition);
const verification = () => getRequestEvent().locals.grpc.api(ContactVerificationServiceDefinition);

/** The member's profile and contact addresses. */
export const account = query(async () => {
	self();
	const member = await required(members().getSelf({}));
	return {
		profile: {
			username: member.username ?? '',
			displayName: member.displayName ?? '',
			locale: member.locale ?? '',
			avatarUrl: member.avatarUrl ?? '',
			birthday: member.birthday ?? ''
		},
		addresses: member.contactAddresses.map(({ id, address, verified, isPrimary, isNotification }) => ({
			id,
			address,
			verified,
			isPrimary,
			isNotification
		}))
	};
});

/** Save the member's display name, language, picture and birthday. */
export const saveProfile = form(
	'unchecked',
	async (data: { display_name: string; locale: string; avatar_url: string; birthday: string }) => {
		const memberId = self();
		await guarded(
			getRequestEvent(),
			() =>
				members().updateMemberProfile({
					memberId,
					displayName: optional(data, 'display_name'),
					// Empty resets the language to the site default and clears the picture and birthday.
					locale: field(data, 'locale').trim(),
					avatarUrl: field(data, 'avatar_url').trim(),
					birthday: field(data, 'birthday').trim()
				}),
			// A malformed picture URL or birthday is the member's to fix.
			refusedForm
		);
		return { done: 'profile' as const };
	}
);

/** Change the member's username. */
export const changeUsername = form('unchecked', async (data: { username: string }) => {
	const memberId = self();
	const username = field(data, 'username').trim();
	await guarded(getRequestEvent(), () => members().changeMemberUsername({ memberId, username }));
	return { done: 'username' as const };
});

/** Add an unverified contact address. */
export const addAddress = form('unchecked', async (data: { address: string }) => {
	const memberId = self();
	const address = field(data, 'address').trim();
	await guarded(getRequestEvent(), () => members().addContactAddress({ memberId, address, verified: false }));
	return { done: 'address_added' as const };
});

/** Remove a contact address, `removeAddress.for(addressId)`. */
export const removeAddress = form('unchecked', async (data: { id: string }) => {
	const memberId = self();
	const contactAddressId = field(data, 'id');
	await guarded(getRequestEvent(), () => members().removeContactAddress({ memberId, contactAddressId }));
	return { done: 'address_removed' as const };
});

/** Make a verified contact address, `setPrimaryAddress.for(addressId)`, the primary one. */
export const setPrimaryAddress = form('unchecked', async (data: { id: string }) => {
	const memberId = self();
	const contactAddressId = field(data, 'id');
	await guarded(getRequestEvent(), () => members().setPrimaryContactAddress({ memberId, contactAddressId }));
	return { done: 'primary' as const };
});

/** Send notices only to a verified contact address, `setNotificationAddress.for(addressId)`. */
export const setNotificationAddress = form('unchecked', async (data: { id: string }) => {
	const memberId = self();
	const contactAddressId = field(data, 'id');
	await guarded(getRequestEvent(), () =>
		members().setNotificationContactAddress({ memberId, contactAddressId })
	);
	return { done: 'notification' as const };
});

/** Clear the notice address: notices go to every verified address. */
export const notifyAllAddresses = form('unchecked', async () => {
	const memberId = self();
	await guarded(getRequestEvent(), () =>
		members().setNotificationContactAddress({ memberId, contactAddressId: '' })
	);
	return { done: 'notification' as const };
});

/**
 * Mail a code (and a link) to verify the contact address its submit button
 * names in `address_id`; the result names the address and when the code
 * expires.
 */
export const requestVerification = form('unchecked', async (data: { address_id: string }) => {
	self();
	const contactAddressId = field(data, 'address_id');
	const wait = new RetryAfter();
	try {
		const { expiresAt } = await verification().requestContactVerification({ contactAddressId }, wait.options);
		return { requested: contactAddressId, expiresAt: expiresAt ?? null };
	} catch (e) {
		if (e instanceof ClientError && e.code === Status.RESOURCE_EXHAUSTED) {
			refuse({ error: 'rate_limited', retryAfter: wait.seconds });
		}
		refused(e);
	}
});

/** Verify a contact address, `verifyCode.for(addressId)`, with the code mailed to it. */
export const verifyCode = form('unchecked', async (data: { id: string; code: string }) => {
	self();
	const contactAddressId = field(data, 'id');
	const code = field(data, 'code').trim();
	await guarded(
		getRequestEvent(),
		() => verification().verifyContactAddress({ contactAddressId, code }),
		// A wrong code is the member's typo, not a conflict.
		refusedForm
	);
	return { done: 'verified' as const };
});

/**
 * Verify a contact address through the link mailed to it,
 * `verifyContactLink.for(token)`. Opening the link verifies nothing: the
 * member confirms with a POST, so a mail scanner or a prefetch can't. The
 * result is the address, when it is the signed-in member's.
 */
export const verifyContactLink = form('unchecked', async (data: { id: string }) => {
	const { locals } = getRequestEvent();
	try {
		const { contactAddressId } = await verification().verifyContactLink({ link: field(data, 'id') });
		const address = locals.member?.contactAddresses.find((candidate) => candidate.id === contactAddressId);
		return { verified: address?.address ?? null };
	} catch (e) {
		switch (statusOf(e)) {
			case Status.NOT_FOUND:
				refuse({ error: 'expired' });
			case Status.PERMISSION_DENIED:
				refuse({ error: 'other_member' });
			default:
				throw e;
		}
	}
});
