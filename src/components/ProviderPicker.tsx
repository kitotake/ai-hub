import { useEffect, useRef } from "react";
import { providersByTier, type ProviderId } from "../providers";

const TIER_LABELS: Record<number, string> = {
  0: "Default",
  1: "Popular",
  2: "More",
  3: "Also available",
};

interface Props {
  onPick: (id: ProviderId) => void;
  onClose: () => void;
  /** Désactive les choix pendant qu'une création est en cours. */
  busy?: boolean;
}

/** Choix de l'IA lors d'un « Add instance ». Échap ou « Cancel » ferment sans rien créer. */
export function ProviderPicker({ onPick, onClose, busy = false }: Props) {
  const firstButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    firstButton.current?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const groups = providersByTier();

  return (
    <div id="provider-picker" className="provider-picker" role="dialog" aria-label="Choose an AI for the new instance">
      <p className="provider-picker__title">Add an instance</p>
      {groups.map((group, g) => (
        <section key={group.tier} className="provider-picker__group">
          <h3 className="provider-picker__heading">{TIER_LABELS[group.tier] ?? "Other"}</h3>
          <ul className="provider-picker__list">
            {group.items.map((p, i) => (
              <li key={p.id}>
                <button
                  type="button"
                  ref={g === 0 && i === 0 ? firstButton : undefined}
                  className="provider-picker__item"
                  disabled={busy}
                  onClick={() => onPick(p.id)}
                >
                  <span className="provider-picker__badge" aria-hidden="true">
                    {p.name.slice(0, 1)}
                  </span>
                  <span className="provider-picker__name">{p.name}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      <button type="button" className="provider-picker__cancel" onClick={onClose}>
        Cancel
      </button>
    </div>
  );
}
