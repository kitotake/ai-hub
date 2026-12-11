// Guards WCAG AA (4.5:1) for text colours, for the white avatar glyph on every possible hue and for the
// red dismiss buttons on the banner tints. Reads the real tokens from the SCSS so the guarantee follows
// any future edit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const styles = join(dirname(fileURLToPath(import.meta.url)), "../src/styles");
const tokens = readFileSync(join(styles, "_tokens.scss"), "utf8");
const accounts = readFileSync(join(styles, "_accounts.scss"), "utf8");
const status = readFileSync(join(styles, "_status.scss"), "utf8");

const token = (name) => {
  const m = new RegExp(`\\$${name}:\\s*(#[0-9a-fA-F]{6})`).exec(tokens);
  assert.ok(m, `token $${name} not found`);
  return m[1];
};
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
const lin = (c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const lum = (c) => 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
const ratio = (a, b) => { const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x); return (hi + 0.05) / (lo + 0.05); };
const hsl = (h, s, l) => {
  s /= 100; l /= 100;
  const k = (n) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return [f(0), f(8), f(4)];
};

test("text colours reach AA on every surface they are drawn on", () => {
  const surfaces = ["bg", "surface", "surface-2"].map((n) => [n, rgb(token(n))]);
  for (const fg of ["text", "muted", "accent", "ok", "warn", "bad"]) {
    for (const [bgName, bg] of surfaces) {
      const r = ratio(rgb(token(fg)), bg);
      assert.ok(r >= 4.5, `$${fg} on $${bgName} is ${r.toFixed(2)}:1 (< 4.5)`);
    }
  }
});

test("white avatar glyph reaches AA for every hue", () => {
  const m = /\.avatar\s*\{[\s\S]*?background:\s*hue\(\s*(\d+)%\s*,\s*(\d+)%\s*\)/.exec(accounts);
  assert.ok(m, "avatar background hue(S%, L%) not found");
  const [s, l] = [Number(m[1]), Number(m[2])];
  let worst = Infinity;
  for (let h = 0; h < 360; h += 1) worst = Math.min(worst, ratio([1, 1, 1], hsl(h, s, l)));
  assert.ok(worst >= 4.5, `avatar S${s}% L${l}%: worst contrast ${worst.toFixed(2)}:1`);
});

// Text between the braces of the first rule whose opening "{" comes at or after `from`.
const braceBlock = (src, from, what = "rule") => {
  assert.ok(from >= 0, `${what} not found in _status.scss`);
  const open = src.indexOf("{", from);
  let depth = 0;
  for (let i = open; i < src.length; i += 1) {
    if (src[i] === "{") depth += 1;
    else if (src[i] === "}" && (depth -= 1) === 0) return src.slice(open + 1, i);
  }
  return assert.fail("unbalanced braces");
};
const blend = (fg, bg, alpha) => fg.map((c, i) => alpha * c + (1 - alpha) * bg[i]);
const alphaOf = (src, pattern, what) => {
  const m = pattern.exec(src);
  assert.ok(m, `${what} not found`);
  return Number(m[1]);
};

test("banner dismiss buttons are red and keep AA at rest and on hover", () => {
  const banner = braceBlock(status, status.indexOf("\n.banner {"), ".banner");
  const icon = braceBlock(banner, banner.indexOf(".icon {"), ".banner .icon");
  const hoverAt = icon.indexOf("&:hover");
  const rest = icon.slice(0, hoverAt);
  const hover = braceBlock(icon, hoverAt, ".banner .icon:hover");
  assert.match(rest, /(?:^|\s)color:\s*\$bad;/, "dismiss button must be red ($bad) at rest");
  assert.match(hover, /(?:^|\s)color:\s*\$bad;/, "dismiss button must stay red on hover");
  const hoverAlpha = alphaOf(hover, /background:\s*rgba\(\$bad,\s*([0-9.]+)\)/, "hover background rgba($bad, alpha)");

  // The banners are drawn on the sidebar, whose background is $surface.
  const bad = rgb(token("bad"));
  const surface = rgb(token("surface"));
  const tints = {
    "error banner": blend(bad, surface, alphaOf(banner, /&\.bad\s*\{[^}]*?background:\s*rgba\(\$bad,\s*([0-9.]+)\)/, ".banner.bad background")),
    "info banner": blend(rgb(token("accent")), surface, alphaOf(banner, /&\.info\s*\{[^}]*?background:\s*rgba\(\$accent,\s*([0-9.]+)\)/, ".banner.info background")),
  };
  for (const [name, bg] of Object.entries(tints)) {
    for (const [state, under] of [["at rest", bg], ["on hover", blend(bad, bg, hoverAlpha)]]) {
      const r = ratio(bad, under);
      assert.ok(r >= 4.5, `red dismiss button ${state} on the ${name} is ${r.toFixed(2)}:1 (< 4.5)`);
    }
  }
});
