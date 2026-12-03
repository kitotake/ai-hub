import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, onNotice, onPageState, type PageState, type Snapshot } from "../api";
import { describe, HUE_STEP, nextName, toMessage, type StatusView } from "../lib/format";

const NOTICE_MS = 10_000;

export interface Hub {
  snap: Snapshot | null;
  error: string | null;
  notice: string | null;
  /** Id of the instance a command is currently working on. */
  pending: string | null;
  orphans: string[] | null;
  diagnostics: string | null;
  statusOf: (id: string) => StatusView;
  loadMs: (id: string) => number | null;
  isLoaded: (id: string) => boolean;
  dismissError: () => void;
  dismissNotice: () => void;
  select: (id: string) => Promise<void>;
  create: () => Promise<void>;
  rename: (id: string, name: string) => Promise<boolean>;
  recolor: (id: string, hue: number) => Promise<void>;
  remove: (id: string) => Promise<void>;
  reload: (id: string) => Promise<void>;
  home: (id: string) => Promise<void>;
  navigate: (id: string, url: string) => Promise<boolean>;
  openExternal: (id: string) => Promise<void>;
  setUnloadPolicy: (secs: number) => Promise<void>;
  setCompact: (compact: boolean) => Promise<void>;
  scanOrphans: () => Promise<void>;
  purgeOrphans: () => Promise<void>;
  collectDiagnostics: () => Promise<void>;
}

export function useHub(): Hub {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [pages, setPages] = useState<Record<string, PageState>>({});
  const [loadingSince, setLoadingSince] = useState<Record<string, number>>({});
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const [orphans, setOrphans] = useState<string[] | null>(null);
  const [diagnostics, setDiagnostics] = useState<string | null>(null);
  const [now, setNow] = useState<number>(() => Date.now());
  const noticeTimer = useRef<number | undefined>(undefined);

  const showNotice = useCallback((text: string) => {
    window.clearTimeout(noticeTimer.current);
    setNotice(text);
    noticeTimer.current = window.setTimeout(() => setNotice(null), NOTICE_MS);
  }, []);

  const trackPage = useCallback((p: PageState) => {
    setPages((m) => ({ ...m, [p.id]: p }));
    setLoadingSince((m) => {
      if (p.state === "loading") return m[p.id] === undefined ? { ...m, [p.id]: Date.now() } : m;
      if (m[p.id] === undefined) return m;
      const { [p.id]: _gone, ...rest } = m;
      return rest;
    });
  }, []);

  // Initial state, then live events from the backend.
  useEffect(() => {
    let cancelled = false;
    api
      .state()
      .then((s) => {
        if (cancelled) return;
        setSnap(s);
        if (s.notice) showNotice(s.notice);
        Object.values(s.pages).forEach(trackPage);
      })
      .catch((e: unknown) => setError(toMessage(e)));
    const offPage = onPageState(trackPage);
    const offNotice = onNotice((n) => showNotice(n.text));
    return () => {
      cancelled = true;
      void offPage.then((f) => f());
      void offNotice.then((f) => f());
      window.clearTimeout(noticeTimer.current);
    };
  }, [trackPage, showNotice]);

  // Tick only while something is loading (drives the "slow" derivation).
  const anyLoading = Object.keys(loadingSince).length > 0;
  useEffect(() => {
    if (!anyLoading) return undefined;
    const t = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(t);
  }, [anyLoading]);

  const act = useCallback(
    async (call: () => Promise<Snapshot>, busyId: string | null = null): Promise<Snapshot | null> => {
      setPending(busyId);
      setError(null);
      try {
        const s = await call();
        setSnap(s);
        if (s.notice) showNotice(s.notice);
        return s;
      } catch (e: unknown) {
        setError(toMessage(e));
        return null;
      } finally {
        setPending(null);
      }
    },
    [showNotice],
  );

  const statusOf = useCallback(
    (id: string): StatusView => describe(pages[id], loadingSince[id], now),
    [pages, loadingSince, now],
  );

  const loadedSet = useMemo(() => new Set(snap?.loaded ?? []), [snap]);

  const select = useCallback(async (id: string) => void (await act(() => api.select(id), id)), [act]);

  const create = useCallback(async () => {
    const names = snap?.accounts ?? [];
    const s = await act(() => api.create(nextName(names)));
    if (s?.created) await act(() => api.select(s.created as string), s.created);
  }, [act, snap]);

  const rename = useCallback(async (id: string, name: string) => (await act(() => api.rename(id, name))) !== null, [act]);

  const recolor = useCallback(
    async (id: string, hue: number) => void (await act(() => api.setColor(id, (hue + HUE_STEP) % 360))),
    [act],
  );

  const remove = useCallback(async (id: string) => {
    const s = await act(() => api.remove(id), id);
    if (s) {
      // Forget everything about the deleted instance, including its "loading" timer, otherwise the
      // 1 s ticker would keep running for a page that no longer exists.
      setPages((m) => {
        const { [id]: _gone, ...rest } = m;
        return rest;
      });
      setLoadingSince((m) => {
        const { [id]: _gone, ...rest } = m;
        return rest;
      });
    }
  }, [act]);

  const reload = useCallback(async (id: string) => void (await act(() => api.reload(id), id)), [act]);
  const home = useCallback(async (id: string) => void (await act(() => api.home(id), id)), [act]);
  const navigate = useCallback(
    async (id: string, url: string) => (await act(() => api.navigate(id, url), id)) !== null,
    [act],
  );
  const openExternal = useCallback(async (id: string) => void (await act(() => api.openExternal(id))), [act]);
  const setUnloadPolicy = useCallback(async (secs: number) => void (await act(() => api.setUnloadPolicy(secs))), [act]);
  const setCompact = useCallback(async (compact: boolean) => void (await act(() => api.setCompact(compact))), [act]);

  const scanOrphans = useCallback(async () => {
    setError(null);
    try {
      setOrphans(await api.scanOrphans());
    } catch (e: unknown) {
      setError(toMessage(e));
    }
  }, []);

  const purgeOrphans = useCallback(async () => {
    const s = await act(() => api.purgeOrphans());
    if (s) setOrphans(null);
  }, [act]);

  const collectDiagnostics = useCallback(async () => {
    setError(null);
    let text: string;
    try {
      text = await api.diagnostics();
    } catch (e: unknown) {
      setError(toMessage(e));
      return;
    }
    setDiagnostics(text);
    try {
      await navigator.clipboard.writeText(text);
      showNotice("Diagnostics copied to the clipboard.");
    } catch {
      // Clipboard access can be refused by the webview: the text stays selectable below.
      showNotice("Copy failed: select the report below and copy it manually.");
    }
  }, [showNotice]);

  return {
    snap,
    error,
    notice,
    pending,
    orphans,
    diagnostics,
    statusOf,
    loadMs: (id) => pages[id]?.load_ms ?? null,
    isLoaded: (id) => loadedSet.has(id),
    dismissError: () => setError(null),
    dismissNotice: () => setNotice(null),
    select,
    create,
    rename,
    recolor,
    remove,
    reload,
    home,
    navigate,
    openExternal,
    setUnloadPolicy,
    setCompact,
    scanOrphans,
    purgeOrphans,
    collectDiagnostics,
  };
}
