import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Icon } from "../components/Icon";
import { Title } from "../components/Title";
import { brand } from "../lib/brands";
import { needsWork, useStore } from "../lib/store";
import type { LinkRow } from "../lib/types";
import { statusText } from "../lib/words";

/** Links grouped by the repo folder they come from. */
function groups(links: LinkRow[]): [string, LinkRow[]][] {
  const found = new Map<string, LinkRow[]>();
  for (const link of links) {
    const folder = link.source.split("/")[0] ?? link.source;
    found.set(folder, [...(found.get(folder) ?? []), link]);
  }
  return [...found];
}

export function Links({ links }: { links: LinkRow[] }) {
  const busy = useStore((s) => s.busy);
  const { openPreview, load } = useStore.getState();
  const blocked = busy && `${busy}. One moment`;
  const waiting = links.filter(needsWork);

  return (
    <div className="column">
      <header className="head">
        <Title text="Links" />
        {waiting.length ? (
          <Button strong blocked={blocked} onClick={() => void openPreview(waiting.map((l) => l.id))}>
            Apply {waiting.length}
          </Button>
        ) : (
          <Button working={busy === "Checking links"} blocked={blocked} onClick={() => void load()}>
            Check again
          </Button>
        )}
      </header>
      {groups(links).map(([folder, rows], order) => (
        <Card key={folder} title={folder} order={order} className="list">
          <ul>
            {rows.map((link) => (
              <li key={link.id}>
                <button type="button" className="row" data-waits={needsWork(link)} onClick={() => void openPreview([link.id])}>
                  <span className="dot" data-status={link.status ?? "problem"} />
                  <Icon name={brand(link.name, "file")} size={18} />
                  <span className="row-name">{link.name}</span>
                  <code>{link.problem ?? link.target}</code>
                  <span className="row-end">{statusText(link)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Card>
      ))}
    </div>
  );
}
