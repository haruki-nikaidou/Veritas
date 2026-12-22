import rehypeSanitize, { defaultSchema } from 'rehype-sanitize';
import rehypeStringify from 'rehype-stringify';
import remarkGfm from 'remark-gfm';
import remarkParse from 'remark-parse';
import remarkRehype from 'remark-rehype';
import { unified } from 'unified';

/**
 * remark-rehype drops raw HTML, and the schema what could still run script,
 * such as `javascript:` links. Images are dropped too: one would tell its
 * host who reads the text, and when.
 */
const processor = unified()
	.use(remarkParse)
	.use(remarkGfm)
	.use(remarkRehype)
	.use(rehypeSanitize, { ...defaultSchema, tagNames: defaultSchema.tagNames?.filter((tag) => tag !== 'img') })
	.use(rehypeStringify)
	.freeze();

/** `markdown` nobody vouches for, such as an agent's, as HTML safe for `{@html}`. */
export async function markdownHtml(markdown: string): Promise<string> {
	return String(await processor.process(markdown));
}
