import { Component, type ReactNode } from "react";

/** Without this, one view that fails to draw leaves an empty window. */
export class ProblemBoundary extends Component<{ children: ReactNode }, { error: unknown }> {
  state = { error: null as unknown };

  static getDerivedStateFromError(error: unknown) {
    return { error };
  }

  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <main className="empty" role="alert">
        <h1>Something went wrong</h1>
        <p>The window could not be drawn. Your files are not affected.</p>
        <pre>{String(this.state.error)}</pre>
        <button type="button" className="button strong" onClick={() => location.reload()}>
          <span>Reload</span>
        </button>
      </main>
    );
  }
}
