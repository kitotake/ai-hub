import { hueFor, initialOf } from "../labels";

/** Round monogram with a stable colour per companion. Decorative: the name is always written next to it. */
export function Avatar({ id, name, size = 32 }: { id: string; name: string | null; size?: number }) {
  return (
    <span className="cp-avatar" aria-hidden="true" style={{ ["--hue" as string]: hueFor(id), width: size, height: size, fontSize: Math.round(size * 0.44) }}>
      {initialOf(name)}
    </span>
  );
}
