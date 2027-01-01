import { motion } from "motion/react";
import type { ReactNode } from "react";
import { Button } from "../components/Button";
import { Card } from "../components/Card";
import { Title } from "../components/Title";
import { BLURS, COLOURS, MODES, STYLES, useSettings } from "../lib/settings";
import { useStore } from "../lib/store";
import { updateText, useUpdates } from "../lib/updates";

function Setting({ name, about, children }: { name: ReactNode; about?: string; children: ReactNode }) {
  return (
    <div className="setting">
      <div>
        <h3>{name}</h3>
        {about && <p>{about}</p>}
      </div>
      {children}
    </div>
  );
}

/** The whole row is the switch, so there is no small target to aim for. */
function Toggle({ name, on, onChange }: { name: string; on: boolean; onChange: (on: boolean) => void }) {
  return (
    <button type="button" role="switch" className="setting" aria-checked={on} onClick={() => onChange(!on)}>
      <span>{name}</span>
      <span className="switch">
        <span />
      </span>
    </button>
  );
}

const NAMES: Record<string, string> = { tui: "TUI" };

function Choice<T extends string>(props: { label: string; options: readonly T[]; value: T; onChange: (value: T) => void }) {
  const { label, options, value, onChange } = props;
  return (
    <div className="choice" role="radiogroup" aria-label={label}>
      {options.map((option) => (
        <button key={option} type="button" role="radio" aria-checked={option === value} onClick={() => onChange(option)}>
          {option === value && (
            <motion.span layoutId={`choice-${label}`} className="choice-thumb" transition={{ duration: 0.2, ease: [0.2, 0.9, 0.3, 1] }} />
          )}
          <span>{NAMES[option] ?? option}</span>
        </button>
      ))}
    </div>
  );
}

export function Settings({ repo }: { repo: string }) {
  const { style, colour, mode, blur, opacity, motion: moves, checkOnStart, checkOnFocus, set, setStyle } = useSettings();
  const busy = useStore((s) => s.busy);
  const { chooseRepo, reveal, scan } = useStore.getState();
  const { version, state, check, install } = useUpdates();
  return (
    <div className="column">
      <header className="head">
        <Title text="Settings" />
      </header>

      <Card title="Style" className="list">
        <Setting name="Style">
          <Choice label="Style" options={STYLES} value={style} onChange={setStyle} />
        </Setting>
        <Setting name="Colour">
          <div className="colours" role="radiogroup" aria-label="Colour">
            {COLOURS.map((c) => (
              <button key={c} type="button" role="radio" data-colour={c} aria-checked={c === colour} aria-label={c} title={c} onClick={() => set({ colour: c })} />
            ))}
          </div>
        </Setting>
        <Setting name="Mode">
          <Choice label="Mode" options={MODES} value={mode} onChange={(m) => set({ mode: m })} />
        </Setting>
      </Card>

      <Card title="Window" order={1} className="list">
        <Setting name="Blur">
          <Choice label="Blur" options={BLURS} value={blur} onChange={(b) => set({ blur: b })} />
        </Setting>
        <Setting name="Opacity">
          <div className="slider">
            <input type="range" min={0} max={100} step={1} value={opacity} aria-label="Opacity" style={{ ["--part" as string]: `${opacity}%` }} onChange={(e) => set({ opacity: e.target.valueAsNumber })} />
            <output>{opacity}</output>
          </div>
        </Setting>
        <Toggle name="Animations" on={moves} onChange={(on) => set({ motion: on })} />
      </Card>

      <Card title="Updates" order={2} className="list">
        <Setting name={version ? `Dotfiles ${version}` : "Dotfiles"} about={state.step === "failed" ? state.problem : updateText(state)}>
          {state.step === "available" || state.step === "installing" ? (
            <Button strong working={state.step === "installing"} onClick={() => void install()}>
              Update and restart
            </Button>
          ) : (
            <Button working={state.step === "checking"} onClick={() => void check()}>
              Check now
            </Button>
          )}
        </Setting>
        <Toggle name="Check when the app opens" on={checkOnStart} onChange={(on) => set({ checkOnStart: on })} />
      </Card>

      <Card title="Repo" order={3} className="list">
        <Setting
          name={
            <button type="button" className="text-button" title="Show the folder" onClick={() => void reveal()}>
              {repo}
            </button>
          }
        >
          <Button working={busy === "Looking for your dotfiles"} blocked={busy && `${busy}. One moment`} onClick={() => void scan()}>
            Scan
          </Button>
          <Button working={busy === "Opening the repo"} blocked={busy && `${busy}. One moment`} onClick={() => void chooseRepo()}>
            Change
          </Button>
        </Setting>
        <Toggle name="Look again when I come back" on={checkOnFocus} onChange={(on) => set({ checkOnFocus: on })} />
      </Card>
    </div>
  );
}
