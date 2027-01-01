import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Icon } from "../components/Icon";
import { Title } from "../components/Title";
import { brand } from "../lib/brands";
import { useStore } from "../lib/store";
import type { LinkRow, Overview } from "../lib/types";
import { gitText, statusText } from "../lib/words";

export function Links({ overview, repo }: { overview: Overview; repo: string }) {
  const busy = useStore((s) => s.busy);
  const { openPreview, load, pull, reveal, scan } = useStore.getState();
  const { links, git } = overview;
  const blocked = busy && `${busy}. One moment`;
  const waiting = links.filter((l) => l.status !== "ok");
  const applied = links.filter((l) => l.status === "ok");
  const ready = waiting.filter((l) => l.status !== null);

  const rows = (some: LinkRow[]) => (
    <ul>
      {some.map((link) => (
        <li key={link.id}>
          <button type="button" className="row" data-waits={link.status !== "ok"} onClick={() => void openPreview([link.id])}>
            <span className="dot" data-status={link.status ?? "problem"} />
            <Icon name={brand(link.name, "file")} size={18} />
            <span className="row-name">{link.name}</span>
            <code>{link.problem ?? link.target}</code>
            <span className="row-end">{statusText(link)}</span>
          </button>
        </li>
      ))}
    </ul>
  );

  return (
    <div className="column">
      <header className="head">
        <Title text="Links" />
        {ready.length ? (
          <Button strong blocked={blocked} onClick={() => void openPreview(ready.map((l) => l.id))}>
            Apply {ready.length}
          </Button>
        ) : (
          <Button working={busy === "Checking links"} blocked={blocked} onClick={() => void load()}>
            Check again
          </Button>
        )}
      </header>

      {waiting.length > 0 && (
        <Card title="To apply" count={waiting.length} className="list">
          {rows(waiting)}
        </Card>
      )}
      {applied.length > 0 && (
        <Card title="Applied" count={applied.length} order={1} className="list">
          {rows(applied)}
        </Card>
      )}

      <Card title="Repo" order={2} className="list">
        <div className="setting">
          <div>
            <button type="button" className="text-button" title="Show the folder" onClick={() => void reveal()}>
              {repo}
            </button>
            <p>{gitText(git)}</p>
          </div>
          <div className="ways">
            <Button working={busy === "Getting the latest"} blocked={blocked || (!git?.remote && "This repo has no server to get changes from")} onClick={() => void pull()}>
              Get latest
            </Button>
            <Button blocked={blocked} onClick={() => void scan()}>
              Switch
            </Button>
          </div>
        </div>
      </Card>
    </div>
  );
}
