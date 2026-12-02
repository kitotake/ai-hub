// Guards WCAG AA (4.5:1) for text colours and for the white avatar glyph on every possible hue.
// Reads the real tokens from the SCSS so the guarantee follows any future edit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const styles = join(dirname(fileURLToPath(import.meta.url)), "../src/styles");
const tokens = readFileSync(join(styles, "_tokens.scss"), "utf8");
const accounts = readFileSync(join(styles, "_accounts.scss"), "utf8");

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
