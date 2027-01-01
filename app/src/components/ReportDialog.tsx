import { useState } from "react";
import { getApi } from "../lib/api";
import { issueBody, issueNumber } from "../lib/report";
import { useStore } from "../lib/store";
import type { Report, Sent } from "../lib/types";
import { Button } from "./Button";
import { Dialog } from "./Dialog";

/** An issue that is already written. People add what they were doing, read it, and send it. */
export function ReportDialog({ report }: { report: Report }) {
  const { closeReport, copy, showLog, say } = useStore.getState();
  const [title, setTitle] = useState(report.title);
  const [doing, setDoing] = useState("");
  const [withLog, setWithLog] = useState(true);
  const [working, setWorking] = useState<"send" | "open" | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [sent, setSent] = useState<Sent | null>(null);
  const body = issueBody(report, doing, withLog);
  const blocked = !title.trim() && "Give it a title first";

  const run = async (what: "send" | "open", action: () => Promise<void>) => {
    setWorking(what);
    setProblem(null);
    try {
      await action();
    } catch (e) {
      setProblem(e instanceof Error ? e.message : String(e));
    }
    setWorking(null);
  };
  const send = (again: boolean) => run("send", async () => setSent(await (await getApi()).sendReport(title, body, report.print, again)));
  const browse = (leave: () => void) =>
    run("open", async () => {
      // First, because the browser takes the window's place in front and then copying is refused.
      await navigator.clipboard.writeText(body);
      const cut = await (await getApi()).openReport(title, body);
      say(cut ? "Copied. Paste it into the page" : "Press Create on the page that opened");
      leave();
    });

  if (sent) {
    return (
      <Dialog key="sent" title={sent.known ? "Someone reported this already" : "Sent. Thank you"} onClose={closeReport}>
        {(leave) => (
          <>
            <ul className="changes">
              <li>
                <p>
                  {sent.known ? "The same problem is in issue " : "It is issue "}
                  {issueNumber(sent.url)}. {sent.known && "You can add what you know there."}
                </p>
              </li>
            </ul>
            {problem && <p className="report-problem">{problem}</p>}
            <div className="sheet-buttons">
              {sent.known && (
                <Button working={working === "send"} onClick={() => void send(true)}>
                  Send mine anyway
                </Button>
              )}
              <Button strong onClick={() => void run("open", async () => (await getApi()).openIssue(sent.url).then(leave))}>
                See {issueNumber(sent.url)}
              </Button>
            </div>
          </>
        )}
      </Dialog>
    );
  }

  return (
    <Dialog key="write" title="Report a problem" onClose={closeReport} locked={working !== null}>
      {(leave) => (
        <>
          <div className="report">
            <label>
              Title
              <input type="text" value={title} maxLength={200} onChange={(e) => setTitle(e.target.value)} />
            </label>
            <label>
              What were you doing?
              <textarea rows={3} value={doing} placeholder="Optional, and it helps a lot" onChange={(e) => setDoing(e.target.value)} />
            </label>
            <button type="button" role="switch" className="setting" aria-checked={withLog} onClick={() => setWithLog(!withLog)}>
              <span>Add the last lines of the log</span>
              <span className="switch">
                <span />
              </span>
            </button>
            <section aria-label="What gets sent">
              <h3>What gets sent</h3>
              <pre>{body}</pre>
            </section>
          </div>
          {problem && (
            <p className="report-problem" role="alert">
              {problem}
            </p>
          )}
          <p className="quiet small">Anyone can read it on GitHub. Your name, home folder and keys are taken out, but check it.</p>
          <div className="sheet-buttons">
            <Button onClick={() => void copy(body)}>Copy</Button>
            <Button onClick={() => void showLog()}>Show log</Button>
            <Button strong={!report.account} working={working === "open"} blocked={blocked} onClick={() => void browse(leave)}>
              Open on GitHub
            </Button>
            {report.account && (
              <Button strong working={working === "send"} blocked={blocked} onClick={() => void send(false)}>
                Send as {report.account}
              </Button>
            )}
          </div>
        </>
      )}
    </Dialog>
  );
}
