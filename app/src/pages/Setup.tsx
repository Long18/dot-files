import { useState } from "react";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Icon } from "../components/Icon";
import { brand } from "../lib/brands";
import { type Setup as Progress, useStore } from "../lib/store";

function question({ repos, done }: Progress): string {
  if (repos.length) return repos.length === 1 ? "Is this yours?" : "Which one is yours?";
  return done ? "No dotfiles found" : "Looking for your dotfiles";
}

/** Two ways in: use a repo that is on this computer, or make one. */
export function Setup({ setup, current }: { setup: Progress; current: string | null }) {
  const [off, setOff] = useState(() => setup.configs.filter((c) => c.secret).map((c) => c.target));
  const busy = useStore((s) => s.busy);
  const { useRepo, createRepo, chooseRepo, scan, stopScan, closeSetup } = useStore.getState();
  const blocked = busy && `${busy}. One moment`;
  const chosen = setup.configs.filter((c) => !off.includes(c.target)).map((c) => c.target);

  return (
    <div className="column setup">
      <header className="head">
        <h1 className="title">{question(setup)}</h1>
        <div className="looking" role="status">
          <p>
            {setup.done ? "Looked" : "Looking"} in {setup.folders.toLocaleString("en")} folders on this computer
          </p>
          <code>{setup.done ? "" : setup.now}</code>
        </div>
        <div className="ways">
          {setup.done ? <Button onClick={() => void scan()}>Look again</Button> : <Button onClick={stopScan}>Stop</Button>}
          <Button blocked={blocked} onClick={() => void chooseRepo()}>
            Choose a folder
          </Button>
          {current && <Button onClick={closeSetup}>Cancel</Button>}
        </div>
      </header>

      {setup.repos.length > 0 && (
        <Card title="Use one from this computer" count={setup.repos.length} className="list">
          <ul>
            {setup.repos.map((repo) => (
              <li key={repo} className="split">
                <div className="row">
                  <Icon name="folder" size={18} />
                  <span className="row-name path">{repo}</span>
                </div>
                {repo === current ? (
                  <span className="row-end in-use">In use</span>
                ) : (
                  <Button strong small label={`Use ${repo}`} blocked={blocked} onClick={() => void useRepo(repo)}>
                    Use it
                  </Button>
                )}
              </li>
            ))}
          </ul>
        </Card>
      )}

      <Card title={setup.repos.length ? "Or make a new one" : "Make a new one"} order={1} className="list">
        <p className="lead">
          Copies what you pick into <code>{setup.newRepo}</code>. Your files stay as they are until you apply.
        </p>
        {setup.configs.map((c) => {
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
        <div className="card-foot">
          <Button working={busy === "Creating the repo"} blocked={blocked} onClick={() => void createRepo(chosen)}>
            {chosen.length ? `Make it with ${chosen.length}` : "Make an empty one"}
          </Button>
        </div>
      </Card>
    </div>
  );
}
