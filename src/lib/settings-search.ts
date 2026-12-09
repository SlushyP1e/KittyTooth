// Search for the Settings page. Rows are filtered in place: a row stays visible when every word
// of the query appears in its own text or in its section's name and keywords. Sections carry
// `data-keywords` so settings that only appear once a feature is on (SteamVR, Discord, ...)
// still find their section.

/** Lower-cased words of a query (empty when there is nothing to search for). */
export function terms(query: string): string[] {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

/** Every term appears somewhere in `text`. */
export function matchesAll(text: string, words: string[]): boolean {
  const t = text.toLowerCase();
  return words.every((w) => t.includes(w));
}

/** Settings that live on other pages, so a search in Settings can point there. */
export const OTHER_PAGES: { page: string; title: string; label: string; keywords: string }[] = [
  { page: "osc", title: "OSC", label: "OSC targets, host and port", keywords: "osc target host port ip address vrchat quest 9000" },
  { page: "osc", title: "OSC", label: "Parameter preset", keywords: "preset hrtovrchat ironheart iron heart vrcosc custom parameters avatar" },
  { page: "osc", title: "OSC", label: "VRChat chatbox", keywords: "chatbox chat template text message" },
  { page: "osc", title: "OSC", label: "Avatar parameters and live preview", keywords: "avatar parameters oscquery preview filter only send" },
  { page: "osc", title: "OSC", label: "Triggers (blush, sweat, steam)", keywords: "trigger triggers blush sweat steam bool threshold" },
  { page: "osc", title: "OSC", label: "Keepalive, rate limit, on disconnect", keywords: "keepalive rate limit disconnect hold zero send" },
  { page: "devices", title: "Devices", label: "Bluetooth sensors", keywords: "bluetooth sensor strap scan device connect forget pair" },
  { page: "devices", title: "Devices", label: "Connect automatically, show all devices, demo sensor", keywords: "auto connect automatically show all demo sensor" },
  { page: "source", title: "Source", label: "Heart rate source", keywords: "source ant pulsoid hyperate osc input demo token key" },
  { page: "source", title: "Source", label: "Fall back to a backup source", keywords: "fallback backup source" },
  { page: "history", title: "History", label: "Saved sessions", keywords: "history session sessions save keep retention space export csv" },
];

export function otherPageHits(query: string) {
  const words = terms(query);
  if (!words.length) return [];
  return OTHER_PAGES.filter((o) => matchesAll(`${o.title} ${o.label} ${o.keywords}`, words));
}

export interface SearchResult {
  /** Visible rows (0 when nothing matches); every row when the query is empty. */
  rows: number;
  sections: number;
}

function sectionLabel(section: Element): string {
  return section.querySelector(":scope > .section-label")?.textContent ?? "";
}

/** The searchable rows of a section: the rows of its card (none for a section without one). */
function rowsOf(section: Element): Element[] {
  return [...section.querySelectorAll(":scope > .hairlist > *")];
}

/**
 * Shows the rows and sections of `root` that match `query` and hides the rest. Sections are
 * direct `.section` children of `root`. An empty query shows everything.
 *
 * * Searching a section's name shows the whole section.
 * * Otherwise a row shows when the words appear in it (together with its section's name).
 * * If no row matches but the section's `data-keywords` do, the whole section shows: those
 *   keywords name settings that only appear once the section's feature is turned on.
 */
export function applySearch(root: Element, query: string): SearchResult {
  const words = terms(query);
  let rows = 0;
  let sections = 0;
  for (const section of root.querySelectorAll(":scope > .section")) {
    const label = sectionLabel(section);
    const labelHit = !words.length || matchesAll(label, words);
    const items = rowsOf(section);
    const hits = items.map(
      (row) => labelHit || matchesAll(`${label} ${row.textContent ?? ""} ${row.getAttribute("data-keywords") ?? ""}`, words),
    );
    let visible = hits.filter(Boolean).length;
    const keywordHit = !visible && matchesAll(`${label} ${section.getAttribute("data-keywords") ?? ""}`, words);
    if (keywordHit) {
      hits.fill(true);
      visible = items.length;
    }
    items.forEach((row, i) => row.toggleAttribute("hidden", !hits[i]));
    // A section without card rows (a banner, say) is shown on a match of its whole text.
    const show = items.length ? visible > 0 : keywordHit || labelHit || matchesAll(section.textContent ?? "", words);
    section.toggleAttribute("hidden", !show);
    if (show) {
      sections++;
      rows += items.length ? visible : 1;
    }
  }
  return { rows, sections };
}

/** Text ranges inside visible labels and help text that contain a search word. */
export function matchRanges(root: Element, query: string): Range[] {
  const words = terms(query);
  const out: Range[] = [];
  if (!words.length || typeof document === "undefined") return out;
  for (const el of root.querySelectorAll(":scope > .section :is(.section-label, .slabel, .shelp)")) {
    if (el.closest("[hidden]")) continue;
    const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const text = (n.textContent ?? "").toLowerCase();
      for (const w of words) {
        for (let i = text.indexOf(w); i >= 0; i = text.indexOf(w, i + w.length)) {
          const r = document.createRange();
          r.setStart(n, i);
          r.setEnd(n, i + w.length);
          out.push(r);
        }
      }
    }
  }
  return out;
}
