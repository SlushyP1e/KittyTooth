<script lang="ts">
  import { onMount, tick } from "svelte";
  import { app } from "../stores/app.svelte";
  import Toggle from "../components/Toggle.svelte";
  import Choice from "../components/Choice.svelte";
  import ErrorBanner from "../components/ErrorBanner.svelte";
  import UpdatesSection from "../components/UpdatesSection.svelte";
  import { ACCENT_PRESETS, isCustomAccent } from "../theme";
  import StatusChip from "../components/StatusChip.svelte";
  import { ZONE_NAMES, discordStatus, steamVrStatus } from "../format";
  import { applySearch, matchRanges, otherPageHits, type SearchResult } from "../settings-search";
  import type {
    Motion,
    Smoothing,
    Theme,
    VrAttach,
    VrFadeAngle,
    VrHand,
    VrSize,
    VrWristOffset,
    VrWristSide,
  } from "../types";

  let { navigate }: { navigate?: (v: string) => void } = $props();

  // ---------- search ----------
  let query = $state("");
  let root = $state<HTMLElement>();
  let searchInput = $state<HTMLInputElement>();
  let result = $state<SearchResult | null>(null);
  const elsewhere = $derived(otherPageHits(query));
  const HIGHLIGHT = "kt-search";
  const canHighlight = typeof CSS !== "undefined" && "highlights" in CSS && typeof Highlight !== "undefined";

  function runSearch() {
    if (!root) return;
    result = applySearch(root, query);
    if (canHighlight) {
      const ranges = matchRanges(root, query);
      if (ranges.length) CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges));
      else CSS.highlights.delete(HIGHLIGHT);
    }
  }

  $effect(() => {
    void query;
    runSearch();
  });

  onMount(() => {
    // Rows appear and disappear as settings change (turning on SteamVR, say): filter them too.
    let frame = 0;
    const observer = new MutationObserver(() => {
      if (!query.trim() || frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        runSearch();
      });
    });
    if (root) observer.observe(root, { childList: true, subtree: true, characterData: true });
    // Ctrl+F (or "/" outside a text field) jumps to the search box.
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLElement && !!e.target.closest("input, textarea, select");
      if (((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") || (e.key === "/" && !typing)) {
        e.preventDefault();
        searchInput?.focus();
        searchInput?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      observer.disconnect();
      cancelAnimationFrame(frame);
      window.removeEventListener("keydown", onKey);
      if (canHighlight) CSS.highlights.delete(HIGHLIGHT);
    };
  });

  async function goTo(page: string) {
    query = "";
    await tick();
    navigate?.(page);
  }

  const c = $derived(app.config);
  const s = $derived(app.snapshot);
  const maxHr = $derived(c.zones.age ? 220 - c.zones.age : c.zones.manual_max_hr);
  const a = $derived(c.alerts);
  const vr = $derived(c.steamvr);
  const vrStatus = $derived(steamVrStatus(app.steamvr));
  const dc = $derived(c.discord);
  const dcStatus = $derived(discordStatus(app.discord));
  const OPACITY_OPTIONS = [40, 60, 80, 90, 100].map((v) => ({ value: String(v), label: `${v}%` }));
  let confirmReset = $state(false);

  function setAlertNum(key: "high_bpm" | "low_bpm" | "sustain_secs", raw: string, min: number, max: number) {
    const v = Math.round(Number(raw));
    if (!Number.isFinite(v)) return;
    app.updateConfig((cfg) => (cfg.alerts[key] = Math.min(max, Math.max(min, v))));
  }

  async function testAlert() {
    if (app.saving === "pending") await app.flushConfig();
    await app.run((api) => api.testAlert());
  }
  let copied = $state(false);

  function setThreshold(i: number, v: number) {
    if (!Number.isFinite(v)) return;
    app.updateConfig((cfg) => {
      cfg.zones.thresholds[i] = Math.max(1, Math.min(100, Math.round(v)));
      cfg.zones.thresholds.sort((a, b) => a - b);
    });
  }

  async function copyDiagnostics() {
    const r = await app.run((a) => a.copyDiagnostics());
    if (r !== undefined) {
      copied = true;
      app.toast({ kind: "success", title: "Diagnostics copied", message: "Paste them into your bug report." });
      setTimeout(() => (copied = false), 2500);
    }
  }

  async function copyOverlayUrl() {
    const url = app.info?.overlay_url;
    if (!url) return;
    try {
      await navigator.clipboard.writeText(url);
      app.toast({ kind: "success", title: "Overlay URL copied", message: "Add it in OBS as a Browser source." });
    } catch {
      app.toast({ kind: "info", title: "Copy this URL", message: url });
    }
  }

  async function exportCfg() {
    const p = await app.run((a) => a.exportConfig());
    if (p) app.toast({ kind: "success", title: "Settings exported", message: p });
  }

  async function importCfg() {
    const r = await app.run((a) => a.importConfig());
    if (r) {
      app.config = r.config;
      app.info = r.info;
      app.toast({ kind: "success", title: "Settings imported" });
    }
  }

  async function resetCfg() {
    const r = await app.run((a) => a.resetConfig());
    confirmReset = false;
    if (r) {
      app.config = r.config;
      app.info = r.info;
      app.toast({ kind: "success", title: "Settings reset to defaults" });
    }
  }
</script>

<section class="page" aria-labelledby="set-title" bind:this={root}>
  <header class="page-head searchable">
    <div class="titles">
      <h1 id="set-title" class="page-title">Settings</h1>
      <p class="subtitle" role="status" aria-live="polite">
        {app.saving === "pending" ? "Saving" : app.saving === "saved" ? "All changes saved" : "Changes save automatically"}
      </p>
    </div>
    <div class="search" role="search">
      <svg class="glass" viewBox="0 0 16 16" aria-hidden="true"
        ><circle cx="7" cy="7" r="4.6" /><path d="M10.4 10.4 14 14" /></svg
      >
      <label class="sr-only" for="settings-search">Search settings</label>
      <input
        id="settings-search"
        type="search"
        placeholder="Search settings"
        autocomplete="off"
        spellcheck="false"
        bind:this={searchInput}
        bind:value={query}
        onkeydown={(e) => {
          if (e.key === "Escape" && query) {
            e.preventDefault();
            query = "";
          }
        }}
      />
      {#if query}
        <button class="clear" aria-label="Clear search" onclick={() => ((query = ""), searchInput?.focus())}>
          <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 4.5l7 7M11.5 4.5l-7 7" /></svg>
        </button>
      {:else}
        <kbd class="mono" aria-hidden="true">Ctrl F</kbd>
      {/if}
    </div>
  </header>

  <p class="sr-only" role="status" aria-live="polite">
    {#if query.trim()}{result?.rows
        ? `${result.rows} ${result.rows === 1 ? "setting matches" : "settings match"}`
        : "No settings match"}{/if}
  </p>
  {#if query.trim() && (!result?.rows || elsewhere.length)}
    <div class="results">
      {#if !result?.rows}
        <div class="raised empty">
          <p class="slabel">No settings match &ldquo;{query.trim()}&rdquo;</p>
          <p class="shelp">
            {elsewhere.length ? "It may be on another page:" : "Try a shorter word, like alert, theme or overlay."}
          </p>
        </div>
      {/if}
      {#if elsewhere.length}
        <div class="elsewhere">
          <span class="mono muted small">{result?.rows ? "Also on other pages" : "Other pages"}</span>
          {#each elsewhere as h (h.label)}
            <button class="chip" onclick={() => goTo(h.page)}>{h.label} <span class="muted">· {h.title}</span></button>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <div class="section" data-keywords="smoothing stale timeout jumpy raw ema hrv estimate rmssd">
    <h2 class="section-label">Heart rate</h2>
    <div class="hairlist">
      <div class="srow">
        <div class="stext">
          <span class="slabel">Smoothing</span>
          <p class="shelp">Evens out jumpy readings. The raw value stays available.</p>
        </div>
        <div class="sctrl">
          <Choice
            label="Smoothing"
            value={c.processing.smoothing}
            options={[
              { value: "off", label: "off" },
              { value: "light", label: "light" },
              { value: "medium", label: "medium" },
            ]}
            onchange={(v: Smoothing) => app.updateConfig((cfg) => (cfg.processing.smoothing = v))}
          />
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="stale">Stale timeout</label>
          <p class="shelp">Seconds without data before the sensor counts as disconnected.</p>
        </div>
        <div class="sctrl">
          <input
            id="stale"
            type="number"
            min="2"
            max="60"
            value={c.device.stale_timeout_secs}
            onchange={(e) =>
              app.updateConfig(
                (cfg) =>
                  (cfg.device.stale_timeout_secs = Math.min(60, Math.max(2, Math.round(Number(e.currentTarget.value) || 5)))),
              )}
          />
        </div>
      </div>
      <Toggle
        id="estimate-hrv"
        label="Estimate HRV for avatars"
        hint="When a source sends only your heart rate, work out an HRV estimate from it (HRV falls as heart rate rises) for the avatar's HRV parameter. Measured HRV is always used when there is any; estimates aren't saved to History."
        checked={c.processing.estimate_hrv}
        onchange={(v) => app.updateConfig((cfg) => (cfg.processing.estimate_hrv = v))}
      />
    </div>
  </div>

  <div class="section" data-keywords="zone zones age max heart rate thresholds percent">
    <h2 class="section-label">Zones <span class="spacer"></span><span>max hr {maxHr}</span></h2>
    <div class="hairlist">
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="age">Age</label>
          <p class="shelp">Sets max heart rate to 220 minus age. Leave empty to set it yourself.</p>
        </div>
        <div class="sctrl">
          <input
            id="age"
            type="number"
            min="1"
            max="120"
            placeholder="--"
            value={c.zones.age ?? ""}
            onchange={(e) => {
              const v = Math.round(Number(e.currentTarget.value));
              app.updateConfig((cfg) => (cfg.zones.age = e.currentTarget.value === "" || !(v >= 1 && v <= 120) ? null : v));
            }}
          />
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="maxhr">Max heart rate</label>
          <p class="shelp">Used when age is empty.</p>
        </div>
        <div class="sctrl">
          <input
            id="maxhr"
            type="number"
            min="100"
            max="250"
            disabled={c.zones.age != null}
            value={c.zones.manual_max_hr}
            onchange={(e) =>
              app.updateConfig(
                (cfg) =>
                  (cfg.zones.manual_max_hr = Math.min(250, Math.max(100, Math.round(Number(e.currentTarget.value) || 190)))),
              )}
          />
        </div>
      </div>
      <div class="srow stacked">
        <div class="stext">
          <span class="slabel">Zone thresholds</span>
          <p class="shelp">Lower bound of each zone, in percent of max heart rate.</p>
        </div>
        <div class="zones">
          {#each c.zones.thresholds as t, i (i)}
            <label class="field">
              <span class="flabel">{i + 1} · {ZONE_NAMES[i + 1].toLowerCase()}</span>
              <span class="row">
                <input type="number" min="1" max="100" value={t} onchange={(e) => setThreshold(i, Number(e.currentTarget.value))} />
                <span class="mono muted small">{Math.round((maxHr * t) / 100)}</span>
              </span>
            </label>
          {/each}
        </div>
      </div>
    </div>
  </div>

  <div class="section" data-keywords="alert alerts high low limit sound chime notification chatbox reminder repeat wait test warning">
    <h2 class="section-label">Alerts</h2>
    <div class="hairlist">
      <Toggle
        label="Heart rate alerts"
        hint="Warns you when your heart rate stays too high or too low. Not a medical device: use it as a reminder, not for diagnosis."
        checked={a.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.alerts.enabled = v))}
      />
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="al-high">High alert</label>
          <p class="shelp">Alert at or above this heart rate.</p>
        </div>
        <div class="sctrl row">
          <input
            id="al-high"
            type="number"
            min="40"
            max="250"
            disabled={!a.enabled}
            value={a.high_bpm}
            onchange={(e) => setAlertNum("high_bpm", e.currentTarget.value, 40, 250)}
          /><span class="mono muted small">bpm</span>
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="al-low">Low alert</label>
          <p class="shelp">Alert at or below this heart rate.</p>
        </div>
        <div class="sctrl row">
          <input
            id="al-low"
            type="number"
            min="25"
            max="200"
            disabled={!a.enabled}
            value={a.low_bpm}
            onchange={(e) => setAlertNum("low_bpm", e.currentTarget.value, 25, 200)}
          /><span class="mono muted small">bpm</span>
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <label class="slabel" for="al-sustain">Wait before alerting</label>
          <p class="shelp">Seconds it must stay out of range first, so a single spike doesn't set it off. 0 alerts right away.</p>
        </div>
        <div class="sctrl row">
          <input
            id="al-sustain"
            type="number"
            min="0"
            max="300"
            disabled={!a.enabled}
            value={a.sustain_secs}
            onchange={(e) => setAlertNum("sustain_secs", e.currentTarget.value, 0, 300)}
          /><span class="mono muted small">s</span>
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <span class="slabel">Remind me</span>
          <p class="shelp">Repeats the alert while your heart rate stays out of range.</p>
        </div>
        <div class="sctrl">
          <Choice
            label="Remind me"
            value={String(a.repeat_secs)}
            options={[
              { value: "0", label: "once" },
              { value: "60", label: "1 min" },
              { value: "120", label: "2 min" },
              { value: "300", label: "5 min" },
            ]}
            onchange={(v: string) => app.updateConfig((cfg) => (cfg.alerts.repeat_secs = Number(v)))}
          />
        </div>
      </div>
      <Toggle
        label="Desktop notification"
        checked={a.notify}
        disabled={!a.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.alerts.notify = v))}
      />
      <Toggle
        label="Sound"
        hint="A rising chime for high, a falling one for low."
        checked={a.sound}
        disabled={!a.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.alerts.sound = v))}
      />
      <Toggle
        label="Show in VRChat chatbox"
        hint="Posts the alert above your head so friends nearby can see it, with the chatbox sound. Works even when the regular chatbox is off."
        checked={a.chatbox}
        disabled={!a.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.alerts.chatbox = v))}
      />
      {#if a.chatbox}
        <div class="srow stacked">
          <div class="stext">
            <span class="slabel">Chatbox messages</span>
            <p class="shelp">Same tokens as the chatbox template, like {"{hr}"}. Up to 144 characters.</p>
          </div>
          <div class="texts">
            <label class="field">
              <span class="flabel">high</span>
              <input
                type="text"
                maxlength="144"
                disabled={!a.enabled}
                value={a.high_text}
                onchange={(e) => app.updateConfig((cfg) => (cfg.alerts.high_text = e.currentTarget.value))}
              />
            </label>
            <label class="field">
              <span class="flabel">low</span>
              <input
                type="text"
                maxlength="144"
                disabled={!a.enabled}
                value={a.low_text}
                onchange={(e) => app.updateConfig((cfg) => (cfg.alerts.low_text = e.currentTarget.value))}
              />
            </label>
          </div>
        </div>
      {/if}
      <div class="srow">
        <div class="stext">
          <span class="slabel">Try it</span>
          <p class="shelp">
            Fires a sample high alert with your current choices. No heart rate needed. Avatars using the
            KittyTooth preset also get <span class="mono">KittyTooth/Alert</span> (1 high, 2 low) to animate.
          </p>
        </div>
        <div class="sctrl">
          <button class="btn" disabled={!a.enabled} onclick={testAlert}>Test alert</button>
        </div>
      </div>
    </div>
  </div>

  <div class="section" data-keywords="steamvr vr headset overlay watch wrist hud inside outside position size opacity fade look angle buzz haptics vibration controller">
    <h2 class="section-label">SteamVR <span class="spacer"></span><StatusChip status={vrStatus} /></h2>
    <div class="hairlist">
      <Toggle
        label="Heart rate in your headset"
        hint="A small overlay with your BPM and a controller buzz on alerts, for PC VR through SteamVR. Optional: without SteamVR nothing changes."
        checked={vr.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.steamvr.enabled = v))}
      />
      {#if vr.enabled}
        <div class="srow">
          <div class="stext">
            <span class="slabel">Status</span>
            <p class="shelp" role="status" aria-live="polite">{vrStatus.help}</p>
          </div>
        </div>
        <Toggle
          label="Show overlay"
          hint="Turns red for a high alert and amber for a low one."
          checked={vr.overlay}
          onchange={(v) => app.updateConfig((cfg) => (cfg.steamvr.overlay = v))}
        />
        <div class="srow">
          <div class="stext">
            <span class="slabel">Position</span>
            <p class="shelp">On your wrist like a watch, or always in view.</p>
          </div>
          <div class="sctrl">
            <Choice
              label="Overlay position"
              value={vr.attach}
              options={[
                { value: "left_wrist", label: "left wrist" },
                { value: "right_wrist", label: "right wrist" },
                { value: "hud", label: "in view" },
              ]}
              onchange={(v: VrAttach) => app.updateConfig((cfg) => (cfg.steamvr.attach = v))}
            />
          </div>
        </div>
        {#if vr.attach !== "hud"}
          <div class="srow">
            <div class="stext">
              <span class="slabel">Watch face</span>
              <p class="shelp">On the back of your wrist like a watch, or on the inside.</p>
            </div>
            <div class="sctrl">
              <Choice
                label="Watch face"
                value={vr.wrist_side}
                options={[
                  { value: "outside", label: "outside" },
                  { value: "inside", label: "inside" },
                ]}
                onchange={(v: VrWristSide) => app.updateConfig((cfg) => (cfg.steamvr.wrist_side = v))}
              />
            </div>
          </div>
          <div class="srow">
            <div class="stext">
              <span class="slabel">Watch position</span>
              <p class="shelp">How far up your arm it sits, from by your hand to further up the forearm.</p>
            </div>
            <div class="sctrl">
              <Choice
                label="Watch position"
                value={vr.wrist_offset}
                options={[
                  { value: "near", label: "near hand" },
                  { value: "normal", label: "wrist" },
                  { value: "far", label: "forearm" },
                ]}
                onchange={(v: VrWristOffset) => app.updateConfig((cfg) => (cfg.steamvr.wrist_offset = v))}
              />
            </div>
          </div>
        {/if}
        <div class="srow">
          <div class="stext"><span class="slabel">Size</span></div>
          <div class="sctrl">
            <Choice
              label="Overlay size"
              value={vr.size}
              options={[
                { value: "small", label: "small" },
                { value: "medium", label: "medium" },
                { value: "large", label: "large" },
              ]}
              onchange={(v: VrSize) => app.updateConfig((cfg) => (cfg.steamvr.size = v))}
            />
          </div>
        </div>
        <div class="srow">
          <div class="stext"><span class="slabel">Opacity</span></div>
          <div class="sctrl">
            <Choice
              label="Overlay opacity"
              value={String(vr.opacity)}
              options={OPACITY_OPTIONS}
              onchange={(v: string) => app.updateConfig((cfg) => (cfg.steamvr.opacity = Number(v)))}
            />
          </div>
        </div>
        {#if vr.attach !== "hud"}
          <Toggle
            label="Fade when not looking"
            hint="Like a watch: the wrist overlay fades in when you look at it and out when you look away. Alerts always show."
            checked={vr.fade}
            onchange={(v) => app.updateConfig((cfg) => (cfg.steamvr.fade = v))}
          />
          {#if vr.fade}
            <div class="srow">
              <div class="stext">
                <span class="slabel">Look angle</span>
                <p class="shelp">How close to the middle of your view it must be to show.</p>
              </div>
              <div class="sctrl">
                <Choice
                  label="Look angle"
                  value={vr.fade_angle}
                  options={[
                    { value: "narrow", label: "narrow" },
                    { value: "normal", label: "normal" },
                    { value: "wide", label: "wide" },
                  ]}
                  onchange={(v: VrFadeAngle) => app.updateConfig((cfg) => (cfg.steamvr.fade_angle = v))}
                />
              </div>
            </div>
          {/if}
        {/if}
        <Toggle
          label="Buzz on alerts"
          hint="A heartbeat-like double pulse when a heart rate alert fires or reminds you. Uses the alert settings above; Test alert tries it."
          checked={vr.haptics}
          onchange={(v) => app.updateConfig((cfg) => (cfg.steamvr.haptics = v))}
        />
        <div class="srow">
          <div class="stext"><span class="slabel">Buzz which hand</span></div>
          <div class="sctrl">
            <Choice
              label="Buzz which hand"
              value={vr.haptics_hand}
              options={[
                { value: "left", label: "left" },
                { value: "right", label: "right" },
                { value: "both", label: "both" },
              ]}
              onchange={(v: VrHand) => app.updateConfig((cfg) => (cfg.steamvr.haptics_hand = v))}
            />
          </div>
        </div>
      {/if}
    </div>
  </div>

  <div class="section" data-keywords="discord rich presence rpc status activity button zone device app id">
    <h2 class="section-label">Discord <span class="spacer"></span><StatusChip status={dcStatus} /></h2>
    <div class="hairlist">
      <Toggle
        label="Show on Discord"
        hint="Rich Presence: your profile shows “Playing KittyTooth” with your heart rate, how long it's been open and a link to KittyTooth. Needs the Discord desktop app."
        checked={dc.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.discord.enabled = v))}
      />
      {#if dc.enabled}
        <div class="srow">
          <div class="stext">
            <span class="slabel">Status</span>
            <p class="shelp" role="status" aria-live="polite">{dcStatus.help}</p>
          </div>
        </div>
        <Toggle
          label="Show heart rate zone"
          checked={dc.show_zone}
          onchange={(v) => app.updateConfig((cfg) => (cfg.discord.show_zone = v))}
        />
        <Toggle
          label="Show sensor name"
          checked={dc.show_device}
          onchange={(v) => app.updateConfig((cfg) => (cfg.discord.show_device = v))}
        />
        <Toggle
          label="GitHub button"
          hint="A “Get KittyTooth” button others can click."
          checked={dc.button}
          onchange={(v) => app.updateConfig((cfg) => (cfg.discord.button = v))}
        />
        <div class="srow">
          <div class="stext">
            <label class="slabel" for="discord-app-id">Application ID</label>
            <p class="shelp">Optional. Leave empty to use KittyTooth's own.</p>
          </div>
          <div class="sctrl">
            <input
              id="discord-app-id"
              type="text"
              inputmode="numeric"
              placeholder="built-in"
              value={dc.app_id}
              onchange={(e) =>
                app.updateConfig((cfg) => (cfg.discord.app_id = e.currentTarget.value.replace(/\D/g, "").slice(0, 24)))}
            />
          </div>
        </div>
      {/if}
    </div>
  </div>

  <div class="section" data-keywords="appearance theme dark light accent colour color motion animation reduced">
    <h2 class="section-label">Appearance</h2>
    <div class="hairlist">
      <div class="srow">
        <div class="stext"><span class="slabel">Theme</span></div>
        <div class="sctrl">
          <Choice
            label="Theme"
            value={c.ui.theme}
            options={[
              { value: "dark", label: "dark" },
              { value: "light", label: "light" },
              { value: "system", label: "system" },
            ]}
            onchange={(v: Theme) => app.updateConfig((cfg) => (cfg.ui.theme = v))}
          />
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <span class="slabel">Motion</span>
          <p class="shelp">Springy animations. "system" follows the Windows animation effects setting.</p>
        </div>
        <div class="sctrl">
          <Choice
            label="Motion"
            value={c.ui.motion ?? "on"}
            options={[
              { value: "on", label: "on" },
              { value: "reduced", label: "reduced" },
              { value: "system", label: "system" },
            ]}
            onchange={(v: Motion) => app.updateConfig((cfg) => (cfg.ui.motion = v))}
          />
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <span class="slabel" id="accent-label">Accent</span>
          <p class="shelp">One accent color for the whole app, tray icon included.</p>
        </div>
        <div class="sctrl swatches" role="radiogroup" aria-labelledby="accent-label">
          {#each ACCENT_PRESETS as a (a)}
            <button
              class="swatch"
              role="radio"
              aria-checked={c.ui.accent === a}
              aria-label="Accent {a}"
              title={a}
              style:background="var(--swatch-{a})"
              onclick={() => app.updateConfig((cfg) => (cfg.ui.accent = a))}
            ></button>
          {/each}
          <label class="custom" class:on={isCustomAccent(c.ui.accent)} title="Custom color">
            <input
              type="color"
              value={isCustomAccent(c.ui.accent) ? c.ui.accent : undefined}
              aria-label="Custom accent color"
              oninput={(e) => app.updateConfig((cfg) => (cfg.ui.accent = e.currentTarget.value))}
            />
            <span class="ring" aria-hidden="true" style:background={isCustomAccent(c.ui.accent) ? c.ui.accent : undefined}></span>
            <span class="mono small">custom</span>
          </label>
        </div>
      </div>
    </div>
  </div>

  <div class="section" data-keywords="startup start with windows autostart boot minimized minimised tray close mini window always on top">
    <h2 class="section-label">Startup and windows</h2>
    <div class="hairlist">
      <Toggle label="Start with Windows" checked={c.ui.autostart} onchange={(v) => app.updateConfig((cfg) => (cfg.ui.autostart = v))} />
      <Toggle
        label="Start minimized to tray"
        hint="OSC keeps running from the tray; the window isn't needed."
        checked={c.ui.start_minimized}
        onchange={(v) => app.updateConfig((cfg) => (cfg.ui.start_minimized = v))}
      />
      <Toggle
        label="Close to tray"
        hint="Closing the window keeps KittyTooth running in the tray."
        checked={c.ui.close_to_tray}
        onchange={(v) => app.updateConfig((cfg) => (cfg.ui.close_to_tray = v))}
      />
      <div class="srow">
        <div class="stext">
          <span class="slabel">Mini window</span>
          <p class="shelp">Just the heart and BPM, for streaming setups.</p>
        </div>
        <div class="sctrl"><button class="btn" onclick={() => app.run((a) => a.openMini())}>Open mini window</button></div>
      </div>
      <Toggle
        label="Mini window always on top"
        checked={c.ui.mini_always_on_top}
        onchange={(v) => app.updateConfig((cfg) => (cfg.ui.mini_always_on_top = v))}
      />
    </div>
  </div>

  <UpdatesSection />

  <div class="section" data-keywords="obs overlay stream streaming browser source port url">
    <h2 class="section-label">OBS overlay</h2>
    <div class="hairlist">
      <Toggle
        label="Local browser source"
        hint="A transparent overlay for OBS. Only reachable from this PC."
        checked={c.overlay.enabled}
        onchange={(v) => app.updateConfig((cfg) => (cfg.overlay.enabled = v))}
      />
      {#if c.overlay.enabled}
        <div class="srow">
          <div class="stext">
            <label class="slabel" for="ovport">Port</label>
            <p class="shelp">Add ?size=120&amp;hide=1&amp;pill=1 to the URL to customize.</p>
          </div>
          <div class="sctrl">
            <input
              id="ovport"
              type="number"
              min="1024"
              max="65535"
              value={c.overlay.port}
              onchange={(e) => {
                const v = Math.round(Number(e.currentTarget.value));
                if (v >= 1024 && v <= 65535) app.updateConfig((cfg) => (cfg.overlay.port = v));
              }}
            />
          </div>
        </div>
        {#if app.info?.overlay_url}
          <div class="srow">
            <div class="stext">
              <span class="slabel">URL</span>
              <p class="shelp mono url">{app.info.overlay_url}</p>
            </div>
            <div class="sctrl"><button class="btn small" onclick={copyOverlayUrl}>Copy URL</button></div>
          </div>
        {/if}
      {/if}
    </div>
    {#if c.overlay.enabled && app.info?.overlay_error}
      <ErrorBanner error={app.info.overlay_error} />
    {/if}
  </div>

  <div class="section" data-keywords="export import reset defaults backup file">
    <h2 class="section-label">Your settings</h2>
    <div class="hairlist">
      <div class="srow">
        <div class="stext">
          <span class="slabel">Backup</span>
          <p class="shelp">Save your settings to a file or load them on another PC.</p>
        </div>
        <div class="sctrl">
          <button class="btn" onclick={exportCfg}>Export</button>
          <button class="btn" onclick={importCfg}>Import</button>
        </div>
      </div>
      <div class="srow">
        <div class="stext">
          <span class="slabel">Reset</span>
          <p class="shelp">{confirmReset ? "This forgets your sensor and every setting." : "Back to defaults."}</p>
        </div>
        <div class="sctrl">
          {#if confirmReset}
            <button class="btn danger" onclick={resetCfg}>Yes, reset</button>
            <button class="btn quiet" onclick={() => (confirmReset = false)}>Cancel</button>
          {:else}
            <button class="btn danger" onclick={() => (confirmReset = true)}>Reset to defaults</button>
          {/if}
        </div>
      </div>
    </div>
  </div>

  <div class="section" data-keywords="diagnostics logs log latency debug copy bug report version">
    <h2 class="section-label">Diagnostics</h2>
    <div class="hairlist">
      <Toggle
        label="Debug logging"
        hint="Logs BLE to OSC latency for every packet. Leave off normally."
        checked={c.debug.log_latency}
        onchange={(v) => app.updateConfig((cfg) => (cfg.debug.log_latency = v))}
      />
      <div class="srow facts">
        <dl class="mono">
          <div><dt>version</dt><dd>{app.info?.version ?? "--"}</dd></div>
          <div><dt>platform</dt><dd>{app.info?.platform ?? "--"}</dd></div>
          <div>
            <dt>ble to osc</dt>
            <dd>
              {s.latency.samples
                ? `${(s.latency.avg_us / 1000).toFixed(2)} ms avg / ${(s.latency.max_us / 1000).toFixed(2)} max`
                : "--"}
            </dd>
          </div>
          <div><dt>packets</dt><dd>{s.packets} · {s.rejected_spikes} spikes rejected</dd></div>
          <div class="wide"><dt>logs</dt><dd>{app.info?.log_dir ?? "--"}</dd></div>
        </dl>
      </div>
      <div class="srow">
        <div class="stext">
          <span class="slabel">Copy diagnostics</span>
          <p class="shelp">Status, settings and recent log lines, ready for a bug report.</p>
        </div>
        <div class="sctrl"><button class="btn" onclick={copyDiagnostics}>{copied ? "Copied" : "Copy diagnostics"}</button></div>
      </div>
    </div>
  </div>
</section>

<style>
  /* Search hides rows and sections with the hidden attribute; rows set their own display. */
  .page :global([hidden]) {
    display: none !important;
  }
  .searchable {
    flex-wrap: wrap;
  }
  .search {
    position: relative;
    display: flex;
    align-items: center;
    align-self: center;
    flex: 0 1 280px;
    min-width: 200px;
  }
  .search input {
    appearance: none;
    width: 100%;
    height: 36px;
    padding: 0 64px 0 34px;
    border-radius: var(--r-pill);
    border: 1px solid var(--line-2);
    background: var(--slate-0);
    color: var(--text);
    font-family: var(--sans);
    font-size: 13.5px;
    transition:
      border-color 200ms,
      box-shadow 300ms var(--settle);
  }
  .search input::-webkit-search-cancel-button {
    appearance: none;
  }
  .search input::placeholder {
    color: var(--muted);
  }
  .search input:focus-visible {
    outline: none;
    border-color: var(--pink-line);
    box-shadow: 0 0 0 3px var(--pink-soft);
  }
  .search svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
  }
  .glass {
    position: absolute;
    left: 12px;
    width: 15px;
    height: 15px;
    color: var(--muted);
    pointer-events: none;
  }
  .search kbd,
  .clear {
    position: absolute;
    right: 8px;
  }
  .search kbd {
    padding: 2px 7px;
    border-radius: 6px;
    border: 1px solid var(--line-2);
    font-size: 10.5px;
    color: var(--muted);
    pointer-events: none;
  }
  .clear {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: var(--slate-2);
    color: var(--muted);
    cursor: pointer;
    transition:
      background 150ms,
      color 150ms;
  }
  .clear:hover {
    background: var(--slate-3);
    color: var(--text);
  }
  .clear svg {
    width: 12px;
    height: 12px;
  }
  .results {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
  }
  .empty .shelp {
    margin-top: var(--s1);
  }
  .elsewhere {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s2);
  }
  .elsewhere .small {
    font-size: 11px;
    margin-right: var(--s1);
  }
  .zones {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: var(--s3);
  }
  .zones input {
    width: 64px;
  }
  .small {
    font-size: 12px;
  }
  .texts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s3);
  }
  .texts input {
    width: 100%;
  }
  .swatches {
    gap: 10px;
  }
  .swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 0;
    padding: 0;
    cursor: pointer;
  }
  .swatch[aria-checked="true"] {
    box-shadow:
      0 0 0 2px var(--slate-1),
      0 0 0 4px var(--text);
  }
  .custom {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    cursor: pointer;
    position: relative;
  }
  .custom.on {
    color: var(--text);
  }
  input[type="color"] {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
  }
  .ring {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1px dashed var(--muted);
  }
  .custom.on .ring {
    border: 0;
    box-shadow:
      0 0 0 2px var(--slate-1),
      0 0 0 3.5px var(--text);
  }
  .custom:has(input:focus-visible) {
    outline: 2px solid var(--pink);
    outline-offset: 3px;
    border-radius: var(--r-btn);
  }
  .url {
    color: var(--pink);
  }
  .facts dl {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--s3) var(--s5);
    margin: 0;
    font-size: 12px;
  }
  .facts dt {
    color: var(--muted);
    font-size: 11px;
  }
  .facts dd {
    margin: 2px 0 0;
    color: var(--body);
    word-break: break-all;
  }
  .facts .wide {
    grid-column: 1 / -1;
  }
  @media (max-width: 980px) {
    .zones {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
