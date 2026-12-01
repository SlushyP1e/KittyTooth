import { beforeEach, describe, expect, it } from "vitest";
import { applySearch, matchRanges, matchesAll, otherPageHits, terms } from "./settings-search";

function page(): HTMLElement {
  const root = document.createElement("section");
  root.innerHTML = `
    <header class="page-head"><h1>Settings</h1></header>
    <div class="section" data-keywords="smoothing stale">
      <h2 class="section-label">Heart rate</h2>
      <div class="hairlist">
        <div class="srow" id="smooth"><span class="slabel">Smoothing</span><p class="shelp">Evens out jumpy readings.</p></div>
        <div class="srow" id="stale"><span class="slabel">Stale timeout</span><p class="shelp">Seconds without data.</p></div>
      </div>
    </div>
    <div class="section" data-keywords="watch wrist overlay buzz">
      <h2 class="section-label">SteamVR</h2>
      <div class="hairlist">
        <div class="srow" id="vr"><span class="slabel">SteamVR overlay</span></div>
      </div>
    </div>
    <div class="section" data-keywords="theme colour">
      <h2 class="section-label">Appearance</h2>
      <div class="hairlist">
        <div class="srow" id="theme"><span class="slabel">Theme</span><div>dark light system</div></div>
        <div class="srow" id="accent"><span class="slabel">Accent</span></div>
      </div>
    </div>`;
  document.body.replaceChildren(root);
  return root;
}

const shown = (root: Element, id: string) => !root.querySelector(`#${id}`)!.closest("[hidden]");

describe("settings search", () => {
  let root: HTMLElement;
  beforeEach(() => (root = page()));

  it("splits and matches words", () => {
    expect(terms("  Stale  TIME ")).toEqual(["stale", "time"]);
    expect(matchesAll("Stale timeout", ["stale", "time"])).toBe(true);
    expect(matchesAll("Stale timeout", ["stale", "zone"])).toBe(false);
  });

  it("shows only matching rows and their sections", () => {
    const r = applySearch(root, "stale");
    expect(r).toEqual({ rows: 1, sections: 1 });
    expect(shown(root, "stale")).toBe(true);
    expect(shown(root, "smooth")).toBe(false);
    expect(shown(root, "theme")).toBe(false);
  });

  it("matches current values and words split across section and row", () => {
    applySearch(root, "light");
    expect(shown(root, "theme")).toBe(true);
    expect(shown(root, "accent")).toBe(false);
    // "appearance" is the section, "accent" the row.
    applySearch(root, "appearance accent");
    expect(shown(root, "accent")).toBe(true);
    expect(shown(root, "theme")).toBe(false);
  });

  it("finds a section by keywords for settings that aren't on screen yet", () => {
    const r = applySearch(root, "wrist");
    expect(r.sections).toBe(1);
    expect(shown(root, "vr")).toBe(true);
  });

  it("shows everything again for an empty query, and nothing for no match", () => {
    expect(applySearch(root, "zzz")).toEqual({ rows: 0, sections: 0 });
    expect(applySearch(root, "")).toEqual({ rows: 5, sections: 3 });
    expect(root.querySelectorAll("[hidden]")).toHaveLength(0);
  });

  it("points to settings on other pages", () => {
    expect(otherPageHits("chatbox").map((h) => h.page)).toEqual(["osc"]);
    expect(otherPageHits("pulsoid token")[0].title).toBe("Source");
    expect(otherPageHits("")).toEqual([]);
  });

  it("finds text ranges to highlight, skipping hidden rows", () => {
    applySearch(root, "time");
    const ranges = matchRanges(root, "time");
    expect(ranges.map((r) => r.toString())).toEqual(["time"]);
  });
});
