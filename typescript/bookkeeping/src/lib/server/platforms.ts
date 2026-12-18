/**
 * The subscription platforms a recurring payment may name, with the first
 * of each one's candidate icons the bundled sets have: a brand missing from
 * them has no icon rather than a broken one. The keys are what
 * `RecurringPayment.platform` stores.
 */
import type { Platform } from '#lib/books.js';
import { iconExists } from '#lib/server/icons.js';

const CANDIDATES: [key: string, name: string, icons: string[]][] = [
	['netflix', 'Netflix', ['simple-icons:netflix', 'tabler:brand-netflix']],
	['spotify', 'Spotify', ['simple-icons:spotify', 'tabler:brand-spotify']],
	['youtube', 'YouTube Premium', ['simple-icons:youtube', 'tabler:brand-youtube']],
	['apple_music', 'Apple Music', ['simple-icons:applemusic', 'tabler:brand-apple']],
	['apple_tv', 'Apple TV+', ['simple-icons:appletv', 'tabler:brand-apple']],
	['icloud', 'iCloud+', ['simple-icons:icloud', 'tabler:brand-apple']],
	['amazon_prime', 'Amazon Prime', ['simple-icons:amazonprime', 'simple-icons:amazon', 'tabler:brand-amazon']],
	['disney_plus', 'Disney+', ['simple-icons:disneyplus', 'tabler:brand-disney']],
	['hulu', 'Hulu', ['simple-icons:hulu']],
	['u_next', 'U-NEXT', []],
	['abema', 'ABEMA', ['simple-icons:abema']],
	['dazn', 'DAZN', ['simple-icons:dazn']],
	['crunchyroll', 'Crunchyroll', ['simple-icons:crunchyroll']],
	['niconico', 'niconico', ['simple-icons:niconico']],
	['google_one', 'Google One', ['simple-icons:google', 'tabler:brand-google']],
	['microsoft_365', 'Microsoft 365', ['simple-icons:microsoft', 'tabler:brand-windows']],
	['dropbox', 'Dropbox', ['simple-icons:dropbox', 'tabler:brand-dropbox']],
	['adobe', 'Adobe Creative Cloud', ['simple-icons:adobe', 'tabler:brand-adobe']],
	['notion', 'Notion', ['simple-icons:notion', 'tabler:brand-notion']],
	['github', 'GitHub', ['simple-icons:github', 'tabler:brand-github']],
	['chatgpt', 'ChatGPT', ['simple-icons:openai', 'tabler:brand-openai']],
	['claude', 'Claude', ['simple-icons:claude', 'simple-icons:anthropic']],
	['jetbrains', 'JetBrains', ['simple-icons:jetbrains']],
	['figma', 'Figma', ['simple-icons:figma', 'tabler:brand-figma']],
	['1password', '1Password', ['simple-icons:1password']],
	['bitwarden', 'Bitwarden', ['simple-icons:bitwarden']],
	['nordvpn', 'NordVPN', ['simple-icons:nordvpn']],
	['proton', 'Proton', ['simple-icons:proton']],
	['cloudflare', 'Cloudflare', ['simple-icons:cloudflare', 'tabler:brand-cloudflare']],
	['steam', 'Steam', ['simple-icons:steam', 'tabler:brand-steam']],
	['playstation', 'PlayStation Plus', ['simple-icons:playstation']],
	['nintendo', 'Nintendo Switch Online', ['simple-icons:nintendoswitch', 'simple-icons:nintendo']],
	['xbox', 'Xbox Game Pass', ['simple-icons:xbox', 'tabler:brand-xbox']],
	['discord', 'Discord Nitro', ['simple-icons:discord', 'tabler:brand-discord']],
	['twitch', 'Twitch', ['simple-icons:twitch', 'tabler:brand-twitch']],
	['patreon', 'Patreon', ['simple-icons:patreon', 'tabler:brand-patreon']],
	['pixiv', 'pixivFANBOX', ['simple-icons:pixiv']],
	['x', 'X Premium', ['simple-icons:x', 'tabler:brand-x']],
	['duolingo', 'Duolingo', ['simple-icons:duolingo']],
	['kindle', 'Kindle Unlimited', ['simple-icons:amazon', 'tabler:brand-amazon']],
	['audible', 'Audible', ['simple-icons:audible']],
	['line', 'LINE', ['simple-icons:line', 'tabler:brand-line']]
];

export const PLATFORMS: Platform[] = CANDIDATES.map(([key, name, icons]) => ({
	key,
	name,
	icon: icons.find(iconExists) ?? null
}));
