import { useEffect, useState } from "react";
import { Sparkles, X } from "lucide-react";
import { onNotchState, setExpanded } from "./api";

function App() {
  const [expanded, setLocalExpanded] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    onNotchState((next) => setLocalExpanded(next)).then((off) => {
      if (cancelled) {
        off();
      } else {
        unlisten = off;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && expanded) {
        setLocalExpanded(false);
        void setExpanded(false);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [expanded]);

  const expand = () => {
    setLocalExpanded(true);
    void setExpanded(true);
  };

  const collapse = () => {
    setLocalExpanded(false);
    void setExpanded(false);
  };

  if (!expanded) {
    return (
      <div className="notch-root">
        <button
          className="pill"
          type="button"
          aria-label="Ask anything"
          onClick={expand}
        >
          <Sparkles className="pill-spark" size={15} aria-hidden="true" />
          <span className="pill-status">Ask anything</span>
        </button>
      </div>
    );
  }

  return (
    <div className="notch-root expanded">
      <section className="panel" aria-label="Notch assistant">
        <header className="panel-header">
          <div className="wordmark">
            <Sparkles size={14} aria-hidden="true" />
            <span>Notch</span>
          </div>
          <button
            className="icon-button"
            type="button"
            aria-label="Close notch"
            onClick={collapse}
          >
            <X size={15} aria-hidden="true" />
          </button>
        </header>
        <div className="panel-content">
          <p className="panel-placeholder">Your assistant is getting ready.</p>
        </div>
      </section>
    </div>
  );
}

export default App;
