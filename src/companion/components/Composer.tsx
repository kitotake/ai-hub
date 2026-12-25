import { useEffect, useId, useRef, useState } from "react";
import { CONVERSATION_LIMITS } from "../conversation";

interface Props {
  disabled: boolean;
  waiting: boolean;
  onSend: (text: string) => Promise<boolean>;
  onCancel: () => void;
  placeholder: string;
}

export function Composer({ disabled, waiting, onSend, onCancel, placeholder }: Props) {
  const [text, setText] = useState("");
  const area = useRef<HTMLTextAreaElement>(null);
  const id = useId();
  const length = [...text].length;
  const empty = text.trim().length === 0;

  useEffect(() => {
    const el = area.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 160)}px`;
  }, [text]);

  const submit = async () => {
    if (disabled || waiting || empty) return;
    const sent = text;
    setText("");
    const ok = await onSend(sent);
    if (!ok) setText((current) => current || sent); // refused before anything was written: keep what was typed
    area.current?.focus();
  };

  return (
    <div className="cp-composer">
      <label htmlFor={id} className="cp-sr">
        Votre message
      </label>
      <textarea
        id={id}
        ref={area}
        rows={1}
        value={text}
        placeholder={placeholder}
        disabled={disabled}
        maxLength={CONVERSATION_LIMITS.message_chars}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            void submit();
          }
        }}
      />
      <div className="cp-composer-side">
        {length > 3500 && (
          <span className="cp-count" aria-live="polite">
            {length} / {CONVERSATION_LIMITS.message_chars}
          </span>
        )}
        {waiting ? (
          <button type="button" className="danger" onClick={onCancel}>
            Annuler
          </button>
        ) : (
          <button type="button" className="primary" onClick={() => void submit()} disabled={disabled || empty}>
            Envoyer
          </button>
        )}
      </div>
    </div>
  );
}
