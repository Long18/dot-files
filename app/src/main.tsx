import "@fontsource-variable/jetbrains-mono";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { followProblems, ProblemBoundary } from "./components/Problem";
import "./design/tokens.css";
import "./design/base.css";
import "./design/components.css";
import "./design/styles.css";
import { followSettings } from "./lib/settings";

// Only a real window can show the desktop behind it. A browser gets a painted backdrop instead.
document.documentElement.dataset.window = "__TAURI_INTERNALS__" in window && !navigator.userAgent.includes("Linux") ? "real" : "painted";
followProblems();
followSettings();
createRoot(document.getElementById("root")!).render(
  <ProblemBoundary>
    <App />
  </ProblemBoundary>,
);
