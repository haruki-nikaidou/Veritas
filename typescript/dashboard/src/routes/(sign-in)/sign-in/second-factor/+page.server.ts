import { SignInStepKind } from 'app-protobuf/auth/edge/sign_in';
import { stepPage } from '#lib/server/sign-in.js';
import type { PageServerLoad } from './$types';

/**
 * The methods that add the second factor `@auth/policy` asks for. A load,
 * not a query: the held flow at another step goes to that step's page
 * before this one renders, and a flow that ran out clears its cookie.
 */
export const load: PageServerLoad = (event) => stepPage(event, SignInStepKind.SECOND_FACTOR);
