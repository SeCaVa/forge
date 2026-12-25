import { Component, type ReactNode } from "react";
import { api } from "../lib/api";
import { t } from "../i18n";

interface State {
  error: Error | null;
}

/** Shows what went wrong instead of a blank window, and records it in forge.log. */
export default class ErrorBoundary extends Component<{ children: ReactNode; onReset: () => void }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: { componentStack?: string | null }) {
    api.logError(`${error.message}\n${error.stack ?? ""}\n${info.componentStack ?? ""}`);
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className="page">
        <div className="banner error" role="alert">
          <strong>{t("crash.title")}</strong>
          <span>{t("crash.help")}</span>
          <code>{error.message}</code>
        </div>
        <button
          className="primary"
          onClick={() => {
            this.setState({ error: null });
            this.props.onReset();
          }}
        >
          {t("crash.back")}
        </button>
      </div>
    );
  }
}
