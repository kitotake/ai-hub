import { useId } from "react";
import type { Relationship } from "../contract";
import { PERSONALITIES } from "../labels";

interface Props {
  value: Relationship;
  allowed: Relationship[];
  onChange: (value: Relationship) => void;
}

/** The four personalities. One that the known age does not allow stays visible, disabled, with the reason. */
export function PersonalityPicker({ value, allowed, onChange }: Props) {
  const name = useId();
  return (
    <div className="cp-personalities" role="radiogroup" aria-label="Personnalité">
      {PERSONALITIES.map((p) => {
        const open = allowed.includes(p.id);
        return (
          <label key={p.id} className={`cp-personality${value === p.id ? " selected" : ""}${open ? "" : " locked"}`}>
            <input type="radio" name={name} value={p.id} checked={value === p.id} disabled={!open} onChange={() => onChange(p.id)} />
            <span className="cp-personality-label">{p.label}</span>
            <span className="cp-personality-blurb">{p.blurb}</span>
            {!open && (
              <span className="cp-personality-lock">
                Réservée aux adultes : l'âge n'est pas vérifié, elle reste fermée.
              </span>
            )}
          </label>
        );
      })}
    </div>
  );
}
