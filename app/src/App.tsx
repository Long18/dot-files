import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { useEffect, useState } from "react";
import { Button } from "./components/Button";
import { ChangeDialog } from "./components/ChangeDialog";
import { Dock, type PageId, PAGES } from "./components/Dock";
import { Icon } from "./components/Icon";
import { useSettings } from "./lib/settings";
import { needsWork, useStore } from "./lib/store";
import { useUpdates } from "./lib/updates";
import { Home } from "./pages/Home";
import { Links } from "./pages/Links";
import { Packages } from "./pages/Packages";
import { Settings } from "./pages/Settings";
import { Setup } from "./pages/Setup";

export function App() {
  const [page, setPage] = useState<PageId>("home");
  const { overview, packages, found, preview, busy, error, note } = useStore();
  const { load, loadPackages, scan, chooseRepo, dismissError } = useStore.getState();
  const animations = useSettings((s) => s.motion);
  const updateReady = useUpdates((s) => s.state.step === "available");

  useEffect(() => {
    void load();
    const { checkOnStart } = useSettings.getState();
    void useUpdates.getState().start(checkOnStart);
    const onFocus = () => {
      if (useSettings.getState().checkOnFocus && !useStore.getState().preview) void useStore.getState().load();
    };
    const onKey = (e: KeyboardEvent) => {
      const target = (e.metaKey || e.ctrlKey) && PAGES[Number(e.key) - 1];
      if (!target || useStore.getState().preview) return;
      e.preventDefault();
      setPage(target.id);
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("keydown", onKey);
    };
  }, [load]);

  const repo = overview?.repo ?? null;
  useEffect(() => {
    if (repo && !packages && !busy && !error) void loadPackages();
  }, [repo, packages, busy, error, loadPackages]);

  // First run: look before asking. A failed look shows its error and the folder button.
  const lost = overview !== null && !repo;
  useEffect(() => {
    if (lost && !found && !busy && !error) void scan();
  }, [lost, found, busy, error, scan]);

  const waiting = {
    links: overview?.links.some(needsWork) ?? false,
    packages: packages?.items.some((p) => !p.installed) ?? false,
    settings: updateReady,
  };

  return (
    <MotionConfig reducedMotion={animations ? "user" : "always"}>
      <div className="drag" data-tauri-drag-region />
      <div className="frame" aria-hidden="true" />
      <main id="page" className="page" {...(repo && { role: "tabpanel", "aria-labelledby": `tab-${page}` })}>
        {error && (
          <div className="error" role="alert">
            <pre>{error}</pre>
            <button type="button" aria-label="Dismiss" onClick={dismissError}>
              <Icon name="close" size={18} />
            </button>
          </div>
        )}
        {lost && !found && (
          <div className="view">
            <div className="empty">
              <h1 className="title">{error ? "Where are your dotfiles?" : "Looking for your dotfiles"}</h1>
              <p>{error ? "Pick the folder that has dotfiles.toml in it." : "In your home folder and a few levels down."}</p>
              {error && (
                <Button strong onClick={() => void chooseRepo()}>
                  Choose folder
                </Button>
              )}
            </div>
          </div>
        )}
        {found && (
          <div className="view">
            <Setup found={found} current={repo} />
          </div>
        )}
        {overview && repo && !found && (
          <AnimatePresence mode="wait">
            <motion.div key={page} className="view" exit={{ opacity: 0, scale: 0.985 }} transition={{ duration: 0.12 }}>
              {page === "home" && <Home overview={overview} onOpen={setPage} />}
              {page === "links" && <Links links={overview.links} />}
              {page === "packages" && packages && <Packages packages={packages} />}
              {page === "settings" && <Settings repo={repo} />}
            </motion.div>
          </AnimatePresence>
        )}
      </main>
      <AnimatePresence>
        {note && (
          <motion.p className="note" role="status" initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 6 }} transition={{ duration: 0.2 }}>
            {note}
          </motion.p>
        )}
      </AnimatePresence>
      {repo && !found && <Dock page={page} waiting={waiting} onPick={setPage} />}
      <p className="visually-hidden" role="status">
        {busy ?? ""}
      </p>
      {preview && <ChangeDialog changes={preview} />}
    </MotionConfig>
  );
}
