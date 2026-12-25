import { describe, expect, it } from "vitest";
import { notePreview, tidyMarkdown, splitFrontmatter, wikiLinks } from "../notes";

describe("notes", () => {
  it("keeps frontmatter apart from the text", () => {
    const [head, body] = splitFrontmatter("---\ntags: [a]\n---\n\n# Hi");
    expect(head + body).toBe("---\ntags: [a]\n---\n\n# Hi");
    expect(body).toBe("# Hi");
    expect(splitFrontmatter("no head\n---\nx")[0]).toBe("");
  });

  it("puts escaped wiki links back", () => {
    expect(tidyMarkdown("see \\[\\[Sleep\\_Aids]] and \\[\\[a/B|b\\]\\]")).toBe(
      "see [[Sleep_Aids]] and [[a/B|b]]",
    );
    expect(tidyMarkdown("a [normal](link)")).toBe("a [normal](link)");
  });

  it("treats an untouched editor as empty", () => {
    expect(tidyMarkdown("\u200b\n")).toBe("");
  });

  it("reads the note name out of a wiki link", () => {
    expect(wikiLinks("[[dir/Name#Part|shown]] [[name]] [[Other.md]]")).toEqual(["name", "Other"]);
  });

  it("previews the first real line", () => {
    expect(notePreview("---\na: 1\n---\n# Title\n\n> **Bold** text")).toBe("Bold text");
  });
});
