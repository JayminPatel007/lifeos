/**
 * A Markdown text of LifeOS, for Raycast. Raycast renders what GitHub has,
 * emoji names, and some HTML. The rest of the extended syntax that the app
 * shows is put in those words here. An image becomes a link, because the text
 * is data, and Raycast would load it.
 */
export function raycastMarkdown(text: string): string {
  const parts: string[] = [];
  let open: string[] = [];
  let fence: string | undefined;
  const close = () => {
    if (open.length > 0) parts.push(prose(open.join("\n")));
    open = [];
  };
  for (const line of text.split("\n")) {
    if (fence) {
      parts.push(line);
      const end = /^ *(`{3,}|~{3,})[ \t]*$/.exec(line)?.[1];
      if (end?.startsWith(fence)) fence = undefined;
      continue;
    }
    fence = /^ *(`{3,}(?=[^`]*$)|~{3,})/.exec(line)?.[1];
    if (fence) {
      close();
      parts.push(line);
    } else {
      open.push(line);
    }
  }
  close();
  return parts.join("\n");
}

function prose(text: string): string {
  return withLineBreaks(withDefinitions(inline(text).split("\n"))).join("\n");
}

const INLINE = new RegExp(
  [
    // What keeps its marks: an escape, code, a footnote, an address, a tag.
    /(?<kept>\\[^\n]|(?<ticks>(?<!`)`+)(?!`)(?:(?!\n\s*\n)[^])*?(?<!`)\k<ticks>(?!`)|\[\^[^[\]\s]+\]|(?:https?:\/\/|www\.)[^\s<)]+|<(?!img)[^<>\n]*>)/,
    /(?<image><img)/,
    /!\[(?<alt>[^[\]\n]*)\]\((?<source>[^()\s]+)[^()\n]*\)/,
    /(?<reference>!(?=\[))/,
    // A link to a heading leads nowhere in Raycast.
    /\[(?<jump>[^[\]\n]+)\]\(#[^()\s]*\)/,
    /(?<address>\]\([^()\s]*)/,
    /(?<!=)==(?=[^\s=])(?<marked>(?:(?!\n\s*\n)[^])*?[^\s=])==(?!=)/,
    /(?<!~)~(?<lowered>[^\s~]+)~(?!~)/,
    /\^(?<raised>[^\s^]+)\^/,
    /(?<=^ {0,3}#{1,6}[ \t][^\n]*)(?<name>[ \t]*\{#[^\s{}]+\})[ \t]*$/,
  ]
    .map((part) => part.source)
    .join("|"),
  "gim",
);

function inline(text: string): string {
  return text.replace(INLINE, (whole, ...rest) => {
    const found = rest.at(-1) as Record<string, string | undefined>;
    if (found.image) return "&lt;img";
    if (found.source) return `[${found.alt || found.source}](${found.source})`;
    if (found.reference || found.name) return "";
    if (found.jump) return inline(found.jump);
    // Raycast drops the tag for highlighted text.
    if (found.marked) return `<ins>${inline(found.marked)}</ins>`;
    if (found.lowered) return `<sub>${found.lowered}</sub>`;
    if (found.raised) return `<sup>${found.raised}</sup>`;
    return whole;
  });
}

/** A term with lines under it that start with a colon becomes a bold line over a list. */
function withDefinitions(lines: string[]): string[] {
  const meaning = (line = "") => /^ {0,3}:[ \t]+(.*)$/.exec(line)?.[1];
  const isTerm = (at: number) =>
    !!lines[at]?.trim() && meaning(lines[at]) === undefined && meaning(lines[at + 1]) !== undefined;

  let isInList = false;
  return lines.flatMap((line, at) => {
    if (isTerm(at)) {
      const term = `<strong>${line.trim()}</strong>`;
      const result = isInList ? ["", term] : [term];
      isInList = true;
      return result;
    }
    if (!line.trim()) isInList = false;
    const text = meaning(line);
    return [isInList && text !== undefined ? `- ${text}` : line];
  });
}

/** A line break that was typed stays one, as in the app. */
function withLineBreaks(lines: string[]): string[] {
  return lines.map((line, at) =>
    line.trim() && lines[at + 1]?.trim() ? `${line.trimEnd()}  ` : line,
  );
}
