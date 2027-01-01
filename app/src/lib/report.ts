// The issue as text. It is put together here, so what people read is exactly what gets sent.

import type { Report } from "./types";

/** Three backticks inside a block would end it. */
const block = (text: string) => `\`\`\`\n${text.replaceAll("```", "'''")}\n\`\`\``;

export function issueBody(report: Report, doing: string, withLog: boolean): string {
  const parts = [
    doing.trim() && `### What I was doing\n\n${doing.trim()}`,
    report.problem && `### What went wrong\n\n${block(report.problem)}`,
    `### Computer\n\n${report.facts.map((f) => `- ${f}`).join("\n")}`,
    withLog && report.log && `### Log\n\n<details>\n<summary>The last lines</summary>\n\n${block(report.log)}\n\n</details>`,
    report.problem && `Same problem elsewhere: \`${report.print}\``,
  ];
  return `${parts.filter(Boolean).join("\n\n")}\n`;
}

/** `#12` from the address of an issue. */
export const issueNumber = (url: string) => `#${url.split("/").pop() ?? ""}`;
