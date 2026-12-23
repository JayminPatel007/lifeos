/**
 * Markdown that shows `text` as it was typed. The text is data, so that no
 * part of it becomes a heading, a link, or an image that Raycast would load.
 */
export function plain(text: string): string {
  return text
    .split("\n")
    .map((line) =>
      line
        .replace(/[!-/:-@[-`{-~]/g, "\\$&")
        // Markdown drops spaces at the start, or makes them a code block.
        .replace(/^[ \t]+/, (indent) => "\u00a0".repeat(indent.replaceAll("\t", "    ").length)),
    )
    .join("\n")
    .replace(/([^\n])\n(?=[^\n])/g, "$1  \n");
}
