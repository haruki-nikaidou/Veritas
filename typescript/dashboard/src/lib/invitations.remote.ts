import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { GroupServiceDefinition } from 'app-protobuf/membership/api/group';
import {
	InvitationKind,
	InvitationServiceDefinition,
	InvitationStatus,
	type CreateInvitationRequest
} from 'app-protobuf/membership/api/invitation';
import { ClientError, Status } from 'grpc-client';
import {
	allowed,
	attempt,
	BAD_WINDOW,
	dateOf,
	groupNames,
	memberNames,
	PAGE_SIZE,
	refused,
	required,
	subjectViews
} from '#lib/server/admin.js';
import { field, optional, refuse } from '#lib/server/form.js';

/**
 * Invitations, for the admin console's invitation pages: the list and
 * creating one. InvitationService checks every call.
 */

const invitationService = () => getRequestEvent().locals.grpc.api(InvitationServiceDefinition);

const STATUSES = {
	[InvitationStatus.PENDING]: 'pending',
	[InvitationStatus.ACCEPTED]: 'accepted',
	[InvitationStatus.EXPIRED]: 'expired',
	[InvitationStatus.REVOKED]: 'revoked',
	[InvitationStatus.USED_UP]: 'used_up'
} as const satisfies Partial<Record<InvitationStatus, string>>;

/** How long a new invitation works unless the form says otherwise. */
const DEFAULT_DAYS = 7;

/**
 * A page of invitations, newest first, `pageToken` from the page's
 * `?page=`, with the names of whom they are for and who created them.
 */
export const invitationList = query('unchecked', async (pageToken: string) => {
	if (typeof pageToken !== 'string') error(400, 'Bad request');
	const { grpc } = getRequestEvent().locals;
	const listed = await required(invitationService().listInvitations({ page: { pageSize: PAGE_SIZE, pageToken } }));
	const { invitations } = listed;
	const [members, groups, creators] = await Promise.all([
		memberNames(
			grpc,
			invitations.flatMap(({ memberId }) => memberId ?? [])
		),
		groupNames(
			grpc,
			invitations.flatMap(({ groupId }) => groupId ?? [])
		),
		subjectViews(
			grpc,
			invitations.map(({ createdBy }) => createdBy)
		)
	]);
	return {
		invitations: invitations.map((invitation, i) => ({
			id: invitation.id,
			kind: invitation.kind === InvitationKind.PUBLIC ? ('public' as const) : ('individual' as const),
			status: STATUSES[invitation.status as keyof typeof STATUSES] ?? null,
			member:
				invitation.memberId === undefined
					? null
					: { id: invitation.memberId, name: members.get(invitation.memberId) ?? invitation.memberId },
			group:
				invitation.groupId === undefined
					? null
					: { id: invitation.groupId, name: groups.get(invitation.groupId) ?? invitation.groupId },
			useCount: invitation.useCount,
			maxUses: invitation.maxUses ?? null,
			expiresAt: invitation.expiresAt ?? null,
			createdAt: invitation.createdAt ?? null,
			createdBy: creators[i]
		})),
		nextPage: listed.nextPageToken || null
	};
});

/** Revoke the invitation `revokeInvitation.for(invitationId)`. */
export const revokeInvitation = form('unchecked', async (data: { id: string }) => {
	await attempt(() => invitationService().revokeInvitation({ invitationId: field(data, 'id') }));
	return { done: 'revoked' as const };
});

/**
 * What the new invitation page opens with: the group `groupId` (the page's
 * `?group=`) for an invite link, `null` without one or when the member may
 * not read it, and when a new invitation expires by default.
 */
export const invitationDefaults = query('unchecked', async (groupId: string | null) => {
	if (groupId !== null && typeof groupId !== 'string') error(400, 'Bad request');
	const group = groupId
		? await allowed(getRequestEvent().locals.grpc.api(GroupServiceDefinition).getGroup({ groupId }))
		: null;
	return {
		group: group === null ? null : { id: group.id, name: group.name, slug: group.slug },
		defaultExpiry: new Date(Date.now() + DEFAULT_DAYS * 24 * 60 * 60 * 1000)
	};
});

/**
 * Create the invitation of `kind`, expiring at the form's `expires_at`; its
 * link is in this result only. FAILED_PRECONDITION: the site's register
 * mode doesn't allow the kind.
 */
async function create(data: { expires_at: string }, kind: Omit<CreateInvitationRequest, 'expiresAt'>) {
	const expiresAt = dateOf(data, 'expires_at') ?? BAD_WINDOW();
	try {
		const { link } = await invitationService().createInvitation({ expiresAt, ...kind });
		return { link, expiresAt };
	} catch (e) {
		if (e instanceof ClientError && e.code === Status.FAILED_PRECONDITION) refuse({ error: 'register_mode' });
		refused(e);
	}
}

/** An invitation for one person, which creates their member now. */
export const createIndividualInvitation = form(
	'unchecked',
	async (data: { email: string; username: string; display_name: string; expires_at: string }) =>
		create(data, {
			individual: {
				email: optional(data, 'email'),
				username: optional(data, 'username'),
				displayName: optional(data, 'display_name'),
				memberships: [],
				groupGrants: [],
				organizationGrants: []
			}
		})
);

/** A link to share: each redemption creates a member who joins the group. */
export const createPublicInvitation = form(
	'unchecked',
	async (data: { group_id: string; max_uses: string; expires_at: string }) => {
		const groupId = field(data, 'group_id');
		const maxUses = optional(data, 'max_uses');
		const max = maxUses === undefined ? undefined : Number(maxUses);
		if (groupId === '' || (max !== undefined && !(Number.isInteger(max) && max >= 1))) {
			refuse({ error: 'invalid' });
		}
		return create(data, { public: { groupId, maxUses: max } });
	}
);
