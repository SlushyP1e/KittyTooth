<script lang="ts">
  // Heart rate triggers: bool parameters that turn on at a BPM or zone (blush, sweat, steam).
  import { app } from "../stores/app.svelte";
  import Choice from "./Choice.svelte";
  import { ZONE_NAMES, clampInt, normalizeOscAddress } from "../format";
  import type { Trigger, TriggerWhen } from "../types";

  const MAX = 16;
  const triggers = $derived(app.config.osc.triggers);
  const status = $derived(app.snapshot.triggers);
  // Suggestions for new triggers, in order; numbered names after that.
  const NAMES = ["KittyTooth/Blush", "KittyTooth/Sweat", "KittyTooth/Steam"];

  function update(i: number, fn: (t: Trigger) => void) {
    app.updateConfig((c) => {
      const t = c.osc.triggers[i];
      if (t) fn(t);
    });
  }

  function add() {
    app.updateConfig((c) => {
      const taken = new Set(c.osc.triggers.map((t) => t.address));
      const address =
        NAMES.find((n) => !taken.has(n)) ??
        `KittyTooth/Trigger${Array.from({ length: MAX + 1 }, (_, n) => n + 1).find((n) => !taken.has(`KittyTooth/Trigger${n}`))}`;
      const value = [120, 140, 160][c.osc.triggers.length] ?? 150;
      c.osc.triggers.push({ enabled: true, address, when: "bpm", value });
    });
  }

  function setWhen(i: number, when: TriggerWhen) {
    update(i, (t) => {
      t.when = when;
      t.value = when === "zone" ? 4 : 140;
    });
  }

  // Live state of trigger i. Disabled triggers aren't in the status list, so match by order.
  function active(i: number): boolean {
    const n = triggers.slice(0, i + 1).filter((t) => t.enabled).length - 1;
    return triggers[i]?.enabled ? !!status[n]?.active : false;
  }
  function thresholdBpm(i: number): number | null {
    const n = triggers.slice(0, i + 1).filter((t) => t.enabled).length - 1;
    return triggers[i]?.enabled ? (status[n]?.threshold_bpm ?? null) : null;
  }
</script>

<div class="hairlist">
  {#if triggers.length === 0}
    <div class="srow">
      <div class="stext">
        <span class="slabel">No triggers yet</span>
        <p class="shelp">
          A trigger turns a Bool on while your heart rate is high, so your avatar can blush, sweat or steam. It turns off
          a few bpm below, and whenever there's no reading.
        </p>
      </div>
      <div class="sctrl"><button class="btn primary small" onclick={add}>Add trigger</button></div>
    </div>
  {:else}
    {#each triggers as t, i (i)}
      {@const ok = normalizeOscAddress(t.address) != null}
      {@const on = active(i)}
      {@const th = thresholdBpm(i)}
      <div class="srow trig" class:off={!t.enabled}>
        <span class="state" class:on aria-hidden="true"></span>
        <div class="fields">
          <label class="sr-only" for="trig-{i}-addr">Trigger {i + 1} parameter</label>
          <input
            id="trig-{i}-addr"
            class="mono addr"
            type="text"
            value={t.address}
            aria-invalid={!ok}
            onchange={(e) => {
              const v = e.currentTarget.value.trim();
              if (normalizeOscAddress(v)) update(i, (x) => (x.address = v));
            }}
          />
          <span class="cond">
          <span class="mono muted">on at</span>
          <Choice
            label="Trigger {i + 1} compares"
            value={t.when}
            options={[
              { value: "bpm", label: "bpm" },
              { value: "zone", label: "zone" },
            ]}
            onchange={(v: TriggerWhen) => setWhen(i, v)}
          />
          <label class="sr-only" for="trig-{i}-val">Trigger {i + 1} {t.when === "bpm" ? "bpm" : "zone"}</label>
          <input
            id="trig-{i}-val"
            type="number"
            min={t.when === "bpm" ? 30 : 1}
            max={t.when === "bpm" ? 250 : 5}
            value={t.value}
            onchange={(e) =>
              update(i, (x) =>
                (x.value = x.when === "bpm" ? clampInt(e.currentTarget.value, 30, 250, 140) : clampInt(e.currentTarget.value, 1, 5, 4)),
              )}
          />
          <span class="mono muted small">
            {#if t.when === "zone"}{ZONE_NAMES[Math.min(5, t.value)].toLowerCase()}{th != null ? ` · ${th}+ bpm` : ""}{:else}and up{/if}
          </span>
          </span>
        </div>
        <div class="sctrl">
          <span class="tag {on ? 'ok' : 'neutral'}" role="status" aria-label="Trigger {i + 1} is {on ? 'on' : 'off'}"
            >{on ? "on" : "off"}</span
          >
          <button
            class="btn small quiet"
            onclick={() => update(i, (x) => (x.enabled = !x.enabled))}
            title={t.enabled ? "Pause this trigger" : "Turn this trigger back on"}>{t.enabled ? "Pause" : "Resume"}</button
          >
          <button
            class="btn small quiet"
            aria-label="Remove trigger {i + 1}"
            onclick={() => app.updateConfig((c) => c.osc.triggers.splice(i, 1))}>Remove</button
          >
        </div>
      </div>
      {#if !ok}
        <p class="srow invalid-msg">Use a parameter name like KittyTooth/Blush (no spaces or # * , ? [ ] {"{ }"}).</p>
      {/if}
    {/each}
    <div class="srow foot">
      <p class="shelp">
        Add each as a Bool to your avatar's Expression Parameters. Press <b>Send test sweep</b> to watch them switch from
        60 to 180 bpm.
      </p>
      <button class="btn small" disabled={triggers.length >= MAX} onclick={add}>Add trigger</button>
    </div>
  {/if}
</div>

<style>
  .trig {
    gap: var(--s3);
    flex-wrap: wrap;
  }
  .trig.off .fields {
    opacity: 0.55;
  }
  .state {
    width: 8px;
    height: 8px;
    flex: none;
    border-radius: 50%;
    background: var(--slate-3);
    transition:
      background 250ms var(--settle),
      box-shadow 250ms var(--settle);
  }
  .state.on {
    background: var(--green);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--green) 20%, transparent);
  }
  .fields {
    display: flex;
    align-items: center;
    gap: var(--s2);
    flex: 1;
    flex-wrap: wrap;
    min-width: 0;
  }
  .cond {
    display: inline-flex;
    align-items: center;
    gap: var(--s2);
    white-space: nowrap;
  }
  .addr {
    flex: 1 1 180px;
    min-width: 140px;
    max-width: 280px;
  }
  .fields input[type="number"] {
    width: 72px;
  }
  .small {
    font-size: 12px;
  }
  .foot {
    justify-content: space-between;
    min-height: 0;
  }
  .foot .shelp {
    margin: 0;
  }
  .invalid-msg {
    min-height: 0;
    padding-top: 0;
  }
</style>
