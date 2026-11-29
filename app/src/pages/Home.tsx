import { Backdrop } from "../components/Backdrop";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import type { PageId } from "../components/Dock";
import { Meter } from "../components/Meter";
import { SystemCard } from "../components/SystemCard";
import { Icon } from "../components/Icon";
import { Title } from "../components/Title";
import { brand } from "../lib/brands";
import { needsWork, useStore } from "../lib/store";
import type { Overview } from "../lib/types";
import { updateText, useUpdates } from "../lib/updates";
import { COMPUTER, statusText } from "../lib/words";

const SHOWN = 3;

export function Home({ overview, onOpen }: { overview: Overview; onOpen: (page: PageId) => void }) {
  const { packages, busy, installing } = useStore();
  const { openPreview, install, load, loadPackages } = useStore.getState();
  const { version, state } = useUpdates();
  const { check, install: update } = useUpdates.getState();
  const { links } = overview;
  const waiting = links.filter(needsWork);
  const items = packages?.items ?? [];
  const missing = items.filter((p) => !p.installed);
  const blocked = busy && `${busy}. One moment`;

  const lines = [
    ...links.map((l) => `${l.source}  ${l.target}  `),
    ...items.map((p) => `${p.name}  ${p.about.toLowerCase()}  `),
  ];

  return (
    <>
      <Backdrop lines={lines} />
      <div className="home">
        <header className="hero">
          <button type="button" className="hero-button" aria-label="Open Links" onClick={() => onOpen("links")}>
            <Title big text={`${links.length - waiting.length}/${links.length}`} />
          </button>
          <p>
            {COMPUTER[overview.system.os]} · {waiting.length ? `${waiting.length} to apply` : "Everything applied"}
          </p>
        </header>

        <div className="cards">
          <SystemCard system={overview.system} manager={packages?.manager ?? null} order={1} />

          <Card title="Links" note={waiting.length ? String(waiting.length) : undefined} order={2} onOpen={() => onOpen("links")}>
            {waiting.length ? (
              <>
                <ul className="notices">
                  {waiting.slice(0, SHOWN).map((link) => (
                    <li key={link.id}>
                      <button type="button" onClick={() => void openPreview([link.id])}>
                        <Icon name={brand(link.name, "file")} size={18} />
                        <strong>{link.name}</strong>
                        <span>{statusText(link)}</span>
                      </button>
                    </li>
                  ))}
                </ul>
                {waiting.length > SHOWN && (
                  <button type="button" className="text-button" onClick={() => onOpen("links")}>
                    {waiting.length - SHOWN} more
                  </button>
                )}
                <Button strong blocked={blocked} onClick={() => void openPreview(waiting.map((l) => l.id))}>
                  Apply all
                </Button>
              </>
            ) : (
              <>
                <Meter label="Links applied" done={links.length} total={links.length} />
                <p className="quiet">All applied</p>
                <Button working={busy === "Checking links"} blocked={blocked} onClick={() => void load()}>
                  Check again
                </Button>
              </>
            )}
          </Card>

          <Card title="Packages" note={packages?.manager ?? undefined} order={3} onOpen={() => onOpen("packages")}>
            <button type="button" className="meter-button" aria-label="Open Packages" onClick={() => onOpen("packages")}>
              <Meter label="Packages installed" done={items.length - missing.length} total={items.length} />
            </button>
            <p className="quiet">{!packages ? "Checking" : !packages.manager ? "No package manager" : missing.length ? `${missing.length} missing` : "All installed"}</p>
            {missing.length > 0 ? (
              <Button working={installing.length > 0} blocked={blocked} onClick={() => void install(missing.map((p) => p.name))}>
                Install all
              </Button>
            ) : (
              <Button working={busy === "Checking packages"} blocked={blocked} onClick={() => void loadPackages()}>
                Check again
              </Button>
            )}
          </Card>

          <Card title="App" order={4} onOpen={() => onOpen("settings")}>
            <strong className="figure">{version || "..."}</strong>
            <p className="quiet">{updateText(state)}</p>
            {state.step === "available" || state.step === "installing" ? (
              <Button strong working={state.step === "installing"} onClick={() => void update()}>
                Update
              </Button>
            ) : (
              <Button working={state.step === "checking"} onClick={() => void check()}>
                Check
              </Button>
            )}
          </Card>
        </div>
      </div>
    </>
  );
}
