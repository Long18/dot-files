import { AnimatePresence, motion, MotionConfig } from "motion/react";
import { useEffect, useState } from "react";
import { Button } from "./components/Button";
import { ReportDialog } from "./components/ReportDialog";
import { ReviewDialog } from "./components/ReviewDialog";
import { Dock, type PageId, PAGES } from "./components/Dock";
import { Icon } from "./components/Icon";
import { UpdateDialog } from "./components/UpdateDialog";
import { useSettings } from "./lib/settings";
import { needsWork, useStore } from "./lib/store";
import { followUpdates, useUpdates } from "./lib/updates";
import { Home } from "./pages/Home";
import { Links } from "./pages/Links";
import { Packages } from "./pages/Packages";
import { Settings } from "./pages/Settings";
import { Setup } from "./pages/Setup";

export function App() {
  const [page, setPage] = useState<PageId>("home");
  const { overview, packages, loadFailed, packagesFailed, setup, preview, report, busy, error, crash, note } = useStore();
  const { load, loadPackages, scan, dismissError, startReport, lookForCrash, dismissCrash } = useStore.getState();
  const animations = useSettings((s) => s.motion);
  const updateReady = useUpdates((s) => s.state.step === "available" || s.state.step === "stuck");

  useEffect(() => {
    void load();
    void lookForCrash();
    const unfollow = followUpdates(() => useSettings.getState().checkOnStart);
    const onFocus = () => {
      if (useSettings.getState().checkOnFocus && !useStore.getState().preview) void useStore.getState().refresh();
    };
    const onKey = (e: KeyboardEvent) => {
      const target = (e.metaKey || e.ctrlKey) && PAGES[Number(e.key) - 1];
      // A question on screen gets its answer first.
      if (!target || document.querySelector("dialog")) return;
      e.preventDefault();
      setPage(target.id);
    };
    window.addEventListener("focus", onFocus);
    window.addEventListener("keydown", onKey);
    return () => {
      unfollow();
      window.removeEventListener("focus", onFocus);
      window.removeEventListener("keydown", onKey);
    };
  }, [load, lookForCrash]);

  const repo = overview?.repo ?? null;
  useEffect(() => {
    if (repo && !packages && !packagesFailed && !busy) void loadPackages();
  }, [repo, packages, packagesFailed, busy, loadPackages]);

  // First run: look before asking.
  const lost = overview !== null && !repo;
  useEffect(() => {
    if (lost && !setup) void scan();
  }, [lost, setup, scan]);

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
            <Button small onClick={() => void startReport(error)}>
              Report
            </Button>
            <button type="button" aria-label="Dismiss" onClick={dismissError}>
              <Icon name="close" size={18} />
            </button>
          </div>
        )}
        {crash && !error && (
          <div className="error" role="alert">
            <p>The app closed by itself last time. Your files are not affected.</p>
            <Button small onClick={() => void startReport(crash)}>
              Report
            </Button>
            <button type="button" aria-label="Dismiss" onClick={dismissCrash}>
              <Icon name="close" size={18} />
            </button>
          </div>
        )}
        {!overview && loadFailed && !busy && !setup && (
          <div className="view">
            <div className="empty">
              <h1 className="title">Your dotfiles can't be read</h1>
              <p>Fix what the message says, or use another folder.</p>
              <div className="ways">
                <Button onClick={() => void scan()}>Use another folder</Button>
                <Button strong onClick={() => void load()}>
                  Try again
                </Button>
              </div>
            </div>
          </div>
        )}
        {setup && (
          <div className="view">
            <Setup setup={setup} current={repo} />
          </div>
        )}
        {overview && repo && !setup && (
          <AnimatePresence mode="wait">
            <motion.div key={page} className="view" exit={{ opacity: 0, scale: 0.985 }} transition={{ duration: 0.12 }}>
              {page === "home" && <Home overview={overview} onOpen={setPage} />}
              {page === "links" && <Links overview={overview} repo={repo} />}
              {page === "packages" && packages && <Packages packages={packages} />}
              {page === "packages" && !packages && (
                <div className="empty">
                  <h1 className="title">{packagesFailed && !busy ? "The package list can't be read" : "Checking packages"}</h1>
                  {packagesFailed && !busy && (
                    <Button strong onClick={() => void loadPackages()}>
                      Try again
                    </Button>
                  )}
                </div>
              )}
              {page === "settings" && <Settings />}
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
      {repo && !setup && <Dock page={page} waiting={waiting} onPick={setPage} />}
      <p className="visually-hidden" role="status">
        {busy ?? ""}
      </p>
      {preview && !report && <ReviewDialog changes={preview} />}
      {report && <ReportDialog report={report} />}
      {/* One question at a time, and never in the middle of an install. */}
      {!preview && !report && !setup && !busy && <UpdateDialog />}
    </MotionConfig>
  );
}
