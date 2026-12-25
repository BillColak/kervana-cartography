import { sameContent } from "@/lib/notes";
import { expect, it } from "vitest";
import { roundTrip } from "../plate-editor";

it.each([
  "> [!note] Title\n> body",
  "a[^1] b\n\n[^1]: a source",
  "- [ ] do\n- [x] done",
  "#health and #two",
  "R&D, snake_case and a * b",
  "| a | b |\n|:--|--:|\n| 1 | 2 |",
  "- a\n  - b\n\n---\n\n**b** *i* ==h== `c`",
  "see [[Sleep_Aids]] and ![[img.png]]",
])("the rich editor keeps %j", (markdown) => {
  const after = roundTrip(markdown);
  expect(sameContent(markdown, after)).toBe(true);
  expect(after).not.toMatch(/\\([#&_]|\[[\^!])/);
});

it.each([
  "a[^1] b\n\n[^1]: note",
  "[a][b]\n\n[b]: http://x.y",
  "<details>x</details>",
  "%% hidden <b> %%",
])("notices that the rich editor would damage %j", (markdown) =>
  expect(sameContent(markdown, roundTrip(markdown))).toBe(false),
);
