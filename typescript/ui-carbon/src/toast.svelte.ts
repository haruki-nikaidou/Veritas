import type { NotificationData } from 'carbon-components-svelte/src/Notification/NotificationQueue.svelte';

/** What a toast is shown on: the `Toaster` of the root layout. */
export interface ToastQueue {
	add(notification: NotificationData): string;
}

let queue: ToastQueue | undefined;
/** Toasts popped before the `Toaster` mounted. */
const waiting: NotificationData[] = [];

/** Show toasts on `target` from now on; the returned function stops it. */
export function attach(target: ToastQueue): () => void {
	queue = target;
	for (const notification of waiting.splice(0)) target.add(notification);
	return () => {
		if (queue === target) queue = undefined;
	};
}

function pop(notification: NotificationData) {
	if (queue === undefined) waiting.push(notification);
	else queue.add(notification);
}

/** Pop a short Carbon toast notification; the root layout renders `ui-carbon/toaster.svelte`. */
export const toast = {
	success(title: string) {
		pop({ kind: 'success', title, timeout: 5000 });
	},
	error(title: string) {
		pop({ kind: 'error', title, timeout: 8000 });
	},
	info(title: string) {
		pop({ kind: 'info', title, timeout: 5000 });
	}
};
