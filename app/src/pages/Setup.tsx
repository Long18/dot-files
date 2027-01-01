import { useState } from "react";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Icon } from "../components/Icon";
import { brand } from "../lib/brands";
import { useStore } from "../lib/store";
import type { Scan } from "../lib/types";

/** Asks whether a repo found on this computer is the right one, or offers to make one. */
export function Setup({ found, current }: { found: Scan; current: string | null }) {
  const [skipped, setSkipped] = useState(0);
  const [off, setOff] = useState(() => found.configs.filter((c) => c.secret).map((c) => c.target));
  const busy = useStore((s) => s.busy);
  const { useRepo, createRepo, chooseRepo, closeScan } = useStore.getState();
  const blocked = busy && `${busy}. One moment`;
  const repos = found.repos.filter((r) => r !== current);
  const repo = repos[skipped];
  const chosen = found.configs.filter((c) => !off.includes(c.target)).map((c) => c.target);

  const others = (
    <div className="ways">
      <button type="button" className="text-button" onClick={() => void chooseRepo()}>
        Choose a folder
      </button>
      {current && (
        <button type="button" className="text-button" onClick={closeScan}>
          Keep {current}
        </button>
      )}
    </div>
  );

  if (repo) {
    return (
      <div className="empty">
        <h1 className="title">Is this yours?</h1>
        <p>
          Found dotfiles in <code>{repo}</code>
        </p>
        <div className="ways">
          <Button blocked={blocked} onClick={() => setSkipped(skipped + 1)}>
            No
          </Button>
          <Button strong working={busy === "Opening the repo"} blocked={blocked} onClick={() => void useRepo(repo)}>
            Yes, use it
          </Button>
        </div>
        <p className="quiet">You see every change before it happens.</p>
        {others}
      </div>
    );
  }

  return (
    <div className="column setup">
      <header className="head">
        <h1 className="title">{repos.length || current ? "Make a new one?" : "No dotfiles yet. Make them?"}</h1>
        <p className="quiet">
          Creates <code>{found.newRepo}</code> with copies of what you pick.
        </p>
        <Button strong working={busy === "Creating the repo"} blocked={blocked} onClick={() => void createRepo(chosen)}>
          {chosen.length ? `Create with ${chosen.length}` : "Create an empty one"}
        </Button>
        {others}
      </header>
      {found.configs.length > 0 && (
        <Card title="On this computer" className="list">
          {found.configs.map((c) => {
            const on = !off.includes(c.target);
            return (
              <button key={c.target} type="button" role="switch" className="setting pick" aria-checked={on} onClick={() => setOff(on ? [...off, c.target] : off.filter((t) => t !== c.target))}>
                <Icon name={brand(c.name, "file")} size={18} />
                <span>
                  {c.name}
                  <small>{c.secret ? "May hold a key. Check it first" : c.target}</small>
                </span>
                <span className="switch">
                  <span />
                </span>
              </button>
            );
          })}
        </Card>
      )}
    </div>
  );
}
