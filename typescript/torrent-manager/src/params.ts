import { defineParams } from '@sveltejs/kit/params';

export const params = defineParams({
	/** A group of qBittorrent's preferences on the Settings page. */
	preferences: (param) => {
		if (param !== 'downloads' && param !== 'connection' && param !== 'speed' && param !== 'bittorrent') return;
		return param;
	}
});
