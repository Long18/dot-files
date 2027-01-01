import { Component, type ErrorInfo, type ReactNode } from "react";
import { getApi } from "../lib/api";
import { issueBody } from "../lib/report";

const message = (error: unknown) => (error instanceof Error ? (error.stack ?? error.message) : String(error));

/** Without this, one view that fails to draw leaves an empty window. */
export class ProblemBoundary extends Component<{ children: ReactNode }, { error: unknown }> {
  state = { error: null as unknown };

  static getDerivedStateFromError(error: unknown) {
    return { error };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    void getApi().then((api) => api.log("window", `${message(error)}${info.componentStack ?? ""}`));
  }

  /** The dialog may be what broke, so this goes straight to the browser. */
  report = async () => {
    const api = await getApi();
    const draft = await api.draftReport(message(this.state.error));
    await api.openReport(draft.title, issueBody(draft, "", true));
  };

  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <main className="empty" role="alert">
        <h1>Something went wrong</h1>
        <p>The window could not be drawn. Your files are not affected.</p>
        <pre>{String(this.state.error)}</pre>
        <div className="ways">
          <button type="button" className="button" onClick={() => void this.report()}>
            <span>Report it</span>
          </button>
          <button type="button" className="button strong" onClick={() => location.reload()}>
            <span>Reload</span>
          </button>
        </div>
      </main>
    );
  }
}

/** Problems outside of drawing: a click, a timer, a promise nobody waited for. */
export function followProblems() {
  const log = (error: unknown) => void getApi().then((api) => api.log("window", message(error)));
  addEventListener("error", (e) => log(e.error ?? e.message));
  addEventListener("unhandledrejection", (e) => log(e.reason));
}
