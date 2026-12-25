import { useCallback, useEffect, useState } from "react";
import { companionApi } from "../api";
import type { CompanionOverview, CompanionSummary, ProviderView } from "../api-types";
import type { CompanionProfile } from "../contract";
import { explain } from "../errors";

/** The list of companions, the provider profiles and the active companion. Only the backend knows the truth. */
export function useCompanions() {
  const [overview, setOverview] = useState<CompanionOverview | null>(null);
  const [providers, setProviders] = useState<ProviderView[]>([]);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [o, p] = await Promise.all([companionApi.list(), companionApi.providers()]);
      setOverview(o);
      setProviders(p);
      setError(null);
    } catch (e) {
      setError(explain(e));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const active: CompanionSummary | null = overview?.companions.find((c) => c.active) ?? overview?.companions[0] ?? null;

  /** Creates a companion (the identifier is made by the backend) and makes it the active one. */
  const create = useCallback(
    async (profile: CompanionProfile | null): Promise<string> => {
      const id = await companionApi.create(profile);
      await companionApi.setActive(id);
      await refresh();
      return id;
    },
    [refresh],
  );

  const activate = useCallback(
    async (id: string) => {
      await companionApi.setActive(id);
      await refresh();
    },
    [refresh],
  );

  return { overview, providers, active, error, refresh, create, activate };
}
