<script lang="ts">
	import { Carta, MarkdownEditor, type Labels } from 'carta-md';
	import rehypeSanitize from 'rehype-sanitize';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A Markdown field submitted as `name`: a highlighted textarea with a
	 * toolbar, and its preview beside it on a wide screen or in a tab on a
	 * narrow one. `id` is the textarea's, for a label's `for`.
	 */
	let {
		id,
		name,
		value = $bindable(''),
		maxlength,
		required = false
	}: { id: string; name: string; value?: string; maxlength?: number; required?: boolean } = $props();

	// The preview shows what another administrator wrote. remark-rehype already
	// drops raw HTML; rehype-sanitize removes what could still run script, such
	// as `javascript:` links, on the server's render and the browser's alike.
	const carta = new Carta({
		sanitizer: false,
		extensions: [
			{
				transformers: [
					{
						execution: 'sync',
						type: 'rehype',
						transform: ({ processor }) => {
							processor.use(rehypeSanitize);
						}
					}
				]
			}
		]
	});

	const labels: Labels = {
		writeTab: m.markdown_write(),
		previewTab: m.markdown_preview(),
		iconsLabels: {
			heading: m.markdown_heading(),
			bold: m.markdown_bold(),
			italic: m.markdown_italic(),
			strikethrough: m.markdown_strikethrough(),
			quote: m.markdown_quote(),
			code: m.markdown_code(),
			link: m.markdown_link(),
			bulletedList: m.markdown_bulleted_list(),
			numberedList: m.markdown_numbered_list(),
			taskList: m.markdown_task_list(),
			menu: m.markdown_more()
		}
	};
</script>

<div
	class="markdown-editor rounded-md border border-input shadow-xs transition-[color,box-shadow] focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/50 dark:bg-input/30"
>
	<MarkdownEditor
		{carta}
		bind:value
		theme="veritas"
		userLabels={labels}
		textarea={{ id, name, required, maxLength: maxlength }}
	/>
</div>

<style lang="postcss">
	@reference '../../routes/layout.css';

	/* Carta's own components lay the editor out; these rules only theme it. */
	.markdown-editor :global {
		.carta-toolbar {
			@apply h-10 border-b px-2;
		}

		.carta-toolbar-left button {
			@apply h-full cursor-pointer border-b-2 border-transparent px-2 text-sm text-muted-foreground;
		}

		.carta-toolbar-left button.carta-active {
			@apply border-foreground font-medium text-foreground;
		}

		.carta-icon {
			@apply size-7 cursor-pointer rounded-md text-muted-foreground hover:bg-accent hover:text-accent-foreground;
		}

		.carta-icons-menu {
			@apply me-2 rounded-md border bg-popover p-1 text-popover-foreground shadow-md;
		}

		.carta-icon-full {
			@apply gap-2 rounded-sm px-2 py-1.5 text-sm hover:bg-accent hover:text-accent-foreground;
		}

		.carta-wrapper {
			@apply px-3;
		}

		.carta-container > * {
			@apply my-3;
		}

		.carta-input,
		.carta-renderer {
			@apply h-[min(36rem,70vh)] overflow-y-auto;
		}

		.mode-split.carta-container::after {
			content: '';
			@apply absolute inset-y-0 left-1/2 w-px bg-border;
		}

		.mode-split .carta-input {
			@apply pe-3;
		}

		.mode-split .carta-renderer {
			@apply ps-3;
		}

		/* The textarea and the highlighting under it must match to the pixel. */
		.carta-font-code {
			@apply font-mono text-sm/6 tracking-normal;
		}

		/* @tailwindcss/forms rings a focused textarea; the editor's border shows focus instead. */
		.carta-input textarea {
			@apply caret-foreground;
			box-shadow: none;
		}

		.carta-renderer {
			@apply prose prose-sm max-w-none dark:prose-invert;
		}
	}

	/* Carta highlights with a light and a dark theme at once; the dark one's colours are variables. */
	:global(.dark) .markdown-editor :global(.shiki),
	:global(.dark) .markdown-editor :global(.shiki span) {
		color: var(--shiki-dark) !important;
	}
</style>
