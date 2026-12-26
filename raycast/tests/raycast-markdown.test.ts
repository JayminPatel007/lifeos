import assert from "node:assert/strict";
import { test } from "node:test";
import { raycastMarkdown } from "../src/raycast-markdown.ts";

const shows = (typed: string, markdown: string) => assert.equal(raycastMarkdown(typed), markdown);

test("what Raycast renders by itself stays as it was typed", () => {
  for (const text of [
    "# One\n\n**b** *i* ~~gone~~ `c` :tent: www.a.com",
    "- [x] Write\n\n1. a",
    "Why.[^1] And[^big].\n\n[^1]: First.\n\n[^big]: Long.\n\n    More.",
  ])
    shows(text, text);
  assert.match(
    raycastMarkdown("| A | B |\n| :-- | --: |\n| 1 | 2 |"),
    /^\| A \| B \| {2}\n\| :-- /,
  );
});

test("the marks that Raycast does not know become its HTML", () => {
  shows("==very **much**==", "<ins>very **much**</ins>");
  shows("H~2~O, the 2^nd^", "H<sub>2</sub>O, the 2<sup>nd</sup>");
  shows("==H~2~O==", "<ins>H<sub>2</sub>O</ins>");
  shows("## Decide {#decide}\n\n[how I decide](#decide)", "## Decide\n\nhow I decide");
});

test("a definition list becomes a bold line over a list", () => {
  shows(
    "Honesty\n: Say it early.\n: ==Kindly==\nHealth\n: Sleep.",
    "<strong>Honesty</strong>  \n- Say it early.  \n- <ins>Kindly</ins>\n\n<strong>Health</strong>  \n- Sleep.",
  );
});

test("a line break that was typed stays one", () => {
  shows("One\nTwo\n\nThree", "One  \nTwo\n\nThree");
});

test("code, addresses, and escapes keep their marks", () => {
  for (const text of [
    "```\n==a== ~b~ ^c^\n: d\n\n![e](f)\n```",
    "~~~js\n==a==\n~~~",
    "`==a== ~b~` and ``x ` ^c^``",
    "https://a.com/~me/~you?a==b==c",
    "[mine](https://a.com/~me~/)",
    "\\==a== and 2\\^3^",
  ])
    shows(text, text);
});

test("what only looks like syntax stays as it is", () => {
  for (const text of [
    "~5 minutes or ~6 km",
    "a == b and c == d",
    "2^3 and 4^5",
    "=====a",
    "==open",
  ])
    shows(text, text);
});

test("no image is left for Raycast to load", () => {
  shows("![A tree](https://a.com/t.png)", "[A tree](https://a.com/t.png)");
  shows('![](https://a.com/t.png "T")', "[https://a.com/t.png](https://a.com/t.png)");
  shows("![A tree][t]\n\n[t]: https://a.com/t.png", "[A tree][t]\n\n[t]: https://a.com/t.png");
  shows('<IMG src="https://a.com/t.png">', '&lt;img src="https://a.com/t.png">');
});

test("the longest page is ready at once", () => {
  for (const piece of ["==a ", "~a", "^a", "[^", "`a ", "``` ", "![", "<", "# {#a} ", "a\n: b\n"]) {
    const start = performance.now();
    raycastMarkdown(piece.repeat(20_000 / piece.length));
    const time = performance.now() - start;
    assert.ok(time < 2000, `${piece} took ${time} ms`);
  }
});
