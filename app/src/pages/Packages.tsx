import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Icon } from "../components/Icon";
import { Title } from "../components/Title";
import { brand } from "../lib/brands";
import { useStore } from "../lib/store";
import type { PackageRow, Packages as Found } from "../lib/types";

export function Packages({ packages }: { packages: Found }) {
  const { busy, installing, output } = useStore();
  const { install, loadPackages, copy } = useStore.getState();
  const missing = packages.items.filter((p) => !p.installed);
  const installed = packages.items.filter((p) => p.installed);
  const blocked = busy && `${busy}. One moment`;

  const rows = (items: PackageRow[]) => (
    <ul>
      {items.map((p) => (
        <li key={p.name} className="split" data-active={installing.includes(p.name)}>
          <button type="button" className="row" title={`Copy ${p.command}`} onClick={() => void copy(p.command)}>
            <span className="dot" data-status={p.installed ? "ok" : "missing"} />
            <Icon name={brand(p.name, "terminal")} size={18} />
            <span className="row-name">{p.name}</span>
            <span className="row-about">{p.about}</span>
            <span className="row-end swap">
              <span>{p.installed ? "Installed" : ""}</span>
              <span>Copy</span>
            </span>
          </button>
          {!p.installed && (
            <Button small label={`Install ${p.name}`} working={installing.includes(p.name)} blocked={blocked} onClick={() => void install([p.name])}>
              Install
            </Button>
          )}
        </li>
      ))}
    </ul>
  );

  return (
    <div className="column">
      <header className="head">
        <Title text="Packages" />
        {!packages.manager && <p className="quiet">Home shows how to get a package manager.</p>}
        {missing.length ? (
          <Button strong working={installing.length > 1} blocked={blocked} onClick={() => void install(missing.map((p) => p.name))}>
            Install {missing.length}
          </Button>
        ) : (
          <Button working={busy === "Checking packages"} blocked={blocked} onClick={() => void loadPackages()}>
            Check again
          </Button>
        )}
      </header>
      {missing.length > 0 && (
        <Card title="Missing" count={missing.length} className="list">
          {rows(missing)}
        </Card>
      )}
      {installed.length > 0 && (
        <Card title="Installed" count={installed.length} order={1} className="list">
          {rows(installed)}
        </Card>
      )}
      {output && (
        <Card title={packages.manager ?? "Output"} order={2}>
          <pre>{output}</pre>
        </Card>
      )}
    </div>
  );
}
