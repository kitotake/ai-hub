import { useId, useState } from "react";

interface Props {
  label: string;
  values: string[];
  max: number;
  maxChars: number;
  placeholder: string;
  onChange: (values: string[]) => void;
}

/** A short list of words: Enter adds, each chip can be removed. */
export function TagInput({ label, values, max, maxChars, placeholder, onChange }: Props) {
  const id = useId();
  const [draft, setDraft] = useState("");
  const full = values.length >= max;

  const add = () => {
    const word = draft.trim();
    if (!word || full || values.some((v) => v.toLowerCase() === word.toLowerCase())) {
      setDraft("");
      return;
    }
    onChange([...values, word]);
    setDraft("");
  };

  return (
    <div className="cp-field">
      <label htmlFor={id}>
        {label} <small>({values.length}/{max})</small>
      </label>
      <ul className="cp-chips">
        {values.map((v) => (
          <li key={v}>
            {v}
            <button type="button" aria-label={`Retirer ${v}`} onClick={() => onChange(values.filter((x) => x !== v))}>
              ×
            </button>
          </li>
        ))}
      </ul>
      <input
        id={id}
        value={draft}
        maxLength={maxChars}
        disabled={full}
        placeholder={full ? "Limite atteinte" : placeholder}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            add();
          }
        }}
        onBlur={add}
      />
    </div>
  );
}
