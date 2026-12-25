import { Sidebar } from "./components/Sidebar";
import { useHub } from "./hooks/useHub";
import { useEffect } from "react";
import { api } from "./api";

export default function App() {
  const hub = useHub();
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c") {
        event.preventDefault();
        void api.openCompanion().catch(() => undefined);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
  if (!hub.snap) {
    return (
      <div className="boot" role="status">
        {hub.error ? (
          <p className="banner bad" role="alert">
            Could not reach the backend: {hub.error}
          </p>
        ) : (
          <span className="spinner" aria-label="Starting" />
        )}
      </div>
    );
  }

  return <Sidebar hub={hub} snap={hub.snap} />;
}
