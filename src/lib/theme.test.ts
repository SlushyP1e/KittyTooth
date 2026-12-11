import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { applyTheme, readableOn, resolveTheme, withAlpha } from "./theme";

describe("theme", () => {
  it("applies theme and preset accents via data attributes", () => {
    const el = document.createElement("div");
    applyTheme("light", "peach", el);
    expect(el.dataset.theme).toBe("light");
    expect(el.dataset.accent).toBe("peach");
    expect(el.style.getPropertyValue("--pink")).toBe("");
    applyTheme("dark", "not-a-color", el);
    expect(el.dataset.theme).toBe("dark");
    expect(el.dataset.accent).toBe("pink");
  });

  it("derives the accent trio from a custom color", () => {
    const el = document.createElement("div");
    const custom = "#" + "33aa77";
    applyTheme("dark", custom, el);
    expect(el.dataset.accent).toBe("custom");
    expect(el.style.getPropertyValue("--pink")).toBe(custom);
    expect(el.style.getPropertyValue("--pink-deep")).toContain("color-mix");
    expect(el.style.getPropertyValue("--pink-soft")).toContain("transparent");
    applyTheme("dark", "pink", el);
    expect(el.style.getPropertyValue("--pink")).toBe("");
  });

  it("picks readable text on custom accents", () => {
    expect(readableOn("#" + "ffffff")).toBe("black");
    expect(readableOn("#" + "ffadc6")).toBe("black");
    expect(readableOn("#" + "1a1033")).toBe("white");
    expect(readableOn("nope")).toBe("white");
  });

  it("converts computed colors to rgba", () => {
    expect(withAlpha("#" + "ff0080", 0.1)).toBe("rgba(255, 0, 128, 0.1)");
    expect(withAlpha("rgb(1, 2, 3)", 0.5)).toBe("rgba(1, 2, 3, 0.5)");
  });

  it("resolves system theme from the media query", () => {
    expect(resolveTheme("dark")).toBe("dark");
    expect(resolveTheme("system")).toBe("dark"); // jsdom matchMedia stub: no light preference
  });
});

// WCAG AA for small text: every text colour on every background tone, in both themes.
describe("theme contrast", () => {
  // Normalise CRLF checkouts (Windows) so the literal selector below still matches.
  const css = readFileSync(join(__dirname, "..", "tokens.css"), "utf8").replace(/\r\n/g, "\n");
  const block = (selector: string): Record<string, string> => {
    const start = css.indexOf(selector);
    const body = css.slice(start, css.indexOf("}", start));
    return Object.fromEntries([...body.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]]));
  };
  const luminance = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (a: string, b: string) => {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  const themes = {
    dark: block(':root[data-theme="dark"]'),
    light: block(':root[data-theme="light"] {\n  --slate-0'),
  };

  for (const [name, t] of Object.entries(themes)) {
    it(`${name} text colours reach 4.5:1 on every background`, () => {
      for (const fg of ["text", "body", "muted", "dim", "pink", "green", "amber", "red"]) {
        for (const bg of ["slate-0", "slate-1", "card", "slate-2"]) {
          expect(t[fg] && t[bg], `${name} --${fg} / --${bg} defined`).toBeTruthy();
          expect(ratio(t[fg], t[bg]), `${name} --${fg} on --${bg}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    });
  }
});
