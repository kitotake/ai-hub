import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type PageState, type PageStateName, type Snapshot } from "./api";

const SLOW_MS = 20_000;

const LABEL: Record<PageStateName, string> = {
  loading: "Loading…",
  slow: "Still loading. Check network, or open in browser.",
  ready: "claude.ai loaded",
  login: "Sign-in required",
  google: "On Google sign-in page",
  other: "On another site",
  error: "Navigation failed. Reload or open in browser.",
};

const hue = (i: number): string => `hsl(${(i * 67 + 250) % 360} 65% 62%)`;

export default function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [pages, setPages] = useState<Record<string, PageState>>({});
  const [editing, setEditing] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [confirmDel, setConfirmDel] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const timers = useRef<Record<string, number>>({});

  const run = useCallback(async (p: Promise<Snapshot>) => {
    try {
      const s = await p;
      setSnap(s);
      setError(s.notice);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    void run(api.state());
  }, [run]);

  useEffect(() => {
    const un = listen<PageState>("page-state", (ev) => {
      const p = ev.payload;
      window.clearTimeout(timers.current[p.id]);
      if (p.state === "loading") {
        timers.current[p.id] = window.setTimeout(
          () => setPages((m) => ({ ...m, [p.id]: { ...p, state: "slow" } })),
          SLOW_MS,
        );
      }
      setPages((m) => ({ ...m, [p.id]: p }));
    });
    return () => {
      void un.then((f) => f());
    };
  }, []);

  if (!snap) return <div className="app">Starting…</div>;

  const active = snap.accounts.find((a) => a.id === snap.active) ?? null;
  const activePage = active ? pages[active.id] : undefined;

  const commitRename = (id: string) => {
    const name = draft.trim();
    setEditing(null);
    if (name) void run(api.rename(id, name));
  };

  return (
    <div className="app">
      <header>AI Hub <span>POC</span></header>

      <ul className="accounts">
        {snap.accounts.map((a, i) => {
          const st = pages[a.id]?.state;
          const isActive = a.id === snap.active;
          return (
            <li key={a.id} className={isActive ? "active" : ""}>
              {editing === a.id ? (
                <input
                  autoFocus
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                  onBlur={() => commitRename(a.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") commitRename(a.id);
                    if (e.key === "Escape") setEditing(null);
                  }}
                />
              ) : (
                <button className="pick" onClick={() => void run(api.select(a.id))}>
                  <i className={`dot ${st === "loading" ? "spin" : ""}`} style={{ background: hue(i) }} />
                  <span className="name">{a.name}</span>
                </button>
              )}
              <div className="row-actions">
                <button title="Rename" onClick={() => { setEditing(a.id); setDraft(a.name); }}>Rename</button>
                {confirmDel === a.id ? (
                  <button className="danger" onClick={() => { setConfirmDel(null); void run(api.remove(a.id)); }}>
                    Confirm delete
                  </button>
                ) : (
                  <button title="Delete account and its data" onClick={() => setConfirmDel(a.id)}>Delete</button>
                )}
              </div>
            </li>
          );
        })}
      </ul>

      <button className="add" onClick={() => void run(api.create(`Claude ${snap.accounts.length + 1}`))}>
        Add instance
      </button>

      <footer>
        <div className="status" role="status">
          {active ? (
            <>
              <strong>{active.name}</strong>
              <p className={activePage?.state === "error" || activePage?.state === "slow" ? "bad" : ""}>
                {activePage ? LABEL[activePage.state] : "Not loaded yet"}
              </p>
              <div className="tools">
                <button onClick={() => void run(api.reload(active.id))}>Refresh</button>
                <button onClick={() => void run(api.openExternal(active.id))}>Open in browser</button>
              </div>
            </>
          ) : (
            <p>Select an instance to load claude.ai.</p>
          )}
          {error && <p className="bad">{error}</p>}
        </div>
        <label className="toggle">
          <input
            type="checkbox"
            checked={snap.unload_inactive}
            onChange={(e) => void run(api.setUnload(e.target.checked))}
          />
          Unload inactive instances (saves RAM, reloads on switch)
        </label>
      </footer>
    </div>
  );
}
