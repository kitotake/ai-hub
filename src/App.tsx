import { Sidebar } from "./components/Sidebar";
import { useHub } from "./hooks/useHub";
import { Companion } from "./components/Companion";
import { useEffect } from "react";

export default function App() {
  const hub = useHub();
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === "c") {
        event.preventDefault();
        const url = new URL(window.location.href);
        url.searchParams.set("companion", "");
        url.searchParams.set("companionId", "00000000-0000-4000-8000-000000000001");
        window.location.href = url.toString();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);
  if (new URLSearchParams(window.location.search).has("companion")) {
    return <Companion />;
  }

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
