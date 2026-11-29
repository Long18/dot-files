import { systemIcon } from "../lib/brands";
import { useStore } from "../lib/store";
import type { System } from "../lib/types";
import { needText, systemText } from "../lib/words";
import { Button } from "./Button";
import { Card } from "./Card";
import { Icon } from "./Icon";

/** What this computer is, and the one thing to do by hand before the rest works. */
export function SystemCard({ system, manager, order }: { system: System; manager: string | null; order: number }) {
  const { copy, openDeveloperSettings } = useStore.getState();
  const need = system.needs[0];
  const about = systemText(system);

  return (
    <Card title="System" order={order}>
      <span className="logo">
        <Icon name={systemIcon(system)} size={52} />
      </span>
      <strong>{system.name}</strong>
      <p className="quiet">{need ? needText(need) : about}</p>
      {!need && (
        <Button onClick={() => void copy([system.name, about, manager].filter(Boolean).join(", "))}>Copy details</Button>
      )}
      {need?.kind === "developerMode" && (
        <Button strong onClick={() => void openDeveloperSettings()}>
          Open Settings
        </Button>
      )}
      {need?.kind === "manager" && (
        <Button strong onClick={() => void copy(need.command)}>
          Copy command
        </Button>
      )}
    </Card>
  );
}
