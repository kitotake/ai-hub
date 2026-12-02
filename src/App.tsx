import { Sidebar } from "./components/Sidebar";
import { useHub } from "./hooks/useHub";

export default function App() {
  const hub = useHub();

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
