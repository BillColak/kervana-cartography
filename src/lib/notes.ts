/** Helpers for the markdown in a node's note, which may come from an Obsidian vault. */

const FRONTMATTER = /^---\n[\s\S]*?\n---(?:\n+|$)/;

export function splitFrontmatter(markdown: string): [frontmatter: string, body: string] {
  const head = markdown.match(FRONTMATTER)?.[0] ?? "";
  return [head, markdown.slice(head.length)];
}

/**
 * Undo what the markdown writer adds: escaped brackets around [[wiki links]], and an invisible
 * character for every empty line, which would make an empty note look written.
 */
export function tidyMarkdown(markdown: string): string {
  const visible = markdown.replace(/\u200b/g, "");
  if (!visible.trim()) return "";
  return visible.replace(
    /\\?\[\\?\[([^\[\]\n]+?)\\?\]\\?\]/g,
    (_, inner: string) => `[[${inner.replace(/\\([^A-Za-z0-9\s])/g, "$1")}]]`,
  );
}

/** Names a note links to: [[folder/Name#heading|shown text]] gives "Name". */
export function wikiLinks(markdown: string): string[] {
  const names = new Map<string, string>();
  for (const [, inner] of markdown.matchAll(/\[\[([^\[\]\n]+)\]\]/g)) {
    const name = inner.split(/[|#]/)[0].split("/").pop()?.replace(/\.md$/, "").trim();
    if (name) names.set(name.toLowerCase(), name);
  }
  return [...names.values()];
}

/** First line of real text, for previews. */
export function notePreview(markdown: string, max = 80): string {
  const line = splitFrontmatter(markdown)[1]
    .split("\n")
    .map((l) =>
      l
        .replace(/^[>\-*\s]+/, "")
        .replace(/[*_`]/g, "")
        .trim(),
    )
    .find((l) => l && !l.startsWith("#"));
  if (!line) return "";
  return line.length > max ? `${line.slice(0, max).trimEnd()}…` : line;
}

export function countWords(markdown: string): number {
  return splitFrontmatter(markdown)[1].split(/\s+/).filter(Boolean).length;
}
