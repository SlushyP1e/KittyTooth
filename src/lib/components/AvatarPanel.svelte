<script lang="ts">
  // VRChat avatar read from its OSCQuery server or per-avatar OSC config: status, the "only send
  // what the avatar has" switch, the live zone and every parameter KittyTooth sends, matched
  // against the avatar.
  import { app } from "../stores/app.svelte";
  import Toggle from "./Toggle.svelte";
  import Choice from "./Choice.svelte";
  import { ZONE_NAMES, formatOscValue, paramStatus, timeAgo } from "../format";
  import type { OscPreview } from "../types";

  let { preview }: { preview: OscPreview | null } = $props();

  const s = $derived(app.snapshot);
  const avatar = $derived(s.avatar);
  let pick = $state<string | null>(null);
  const targets = $derived(preview?.targets ?? []);
  // VRChat-bound targets first; the picker only shows with more than one target.
  const target = $derived(targets.find((t) => t.id === pick) ?? targets.find((t) => t.vrchat) ?? targets[0] ?? null);
  const used = $derived(new Set(target?.params.map((p) => p.address)));
  // Sent parameters first (in preset order), skipped ones after.
  const rows = $derived(target ? [...target.params.filter((p) => p.sent), ...target.params.filter((p) => !p.sent)] : []);
  const skipped = $derived(target?.params.filter((p) => !p.sent).length ?? 0);
  const zone = $derived(preview?.zone ?? s.zone);
  const live = $derived(preview?.connected ?? false);

  const status = $derived.by(() => {
    if (avatar?.loading && avatar.fetched_ms == null) return "Reading the avatar from VRChat...";
    if (avatar?.error) return avatar.error;
    if (avatar?.fetched_ms) {
      const when = `read ${timeAgo(avatar.fetched_ms)}`;
      return `${avatar.params} parameters on this avatar, ${when}.`;
    }
    if (!s.vrchat) {
      return "Waiting for VRChat. Start it and turn on OSC (Action Menu > Options > OSC); the avatar is read from its log and OSC config.";
    }
    return "Reading the avatar from VRChat...";
  });

  function short(a: string) {
    return a.startsWith("/avatar/parameters/") ? a.slice("/avatar/parameters/".length) : a;
  }
</script>

<div class="hairlist">
  <div class="srow">
    <div class="stext">
      <span class="slabel">
        Current avatar
        {#if avatar?.id}<span class="mono avid" title={avatar.id}>{avatar.id}</span>{/if}
      </span>
      <p class="shelp" role="status">{status}</p>
    </div>
    <div class="sctrl">
      <button
        class="btn small"
        disabled={avatar?.loading}
        onclick={() => app.run((a) => a.refreshAvatar())}
        title="Read the avatar's parameters from VRChat again">{avatar?.loading ? "Reading..." : "Refresh"}</button
      >
    </div>
  </div>
  <Toggle
    id="avatar-filter"
    label="Only send what the avatar has"
    hint="Skips parameters your current avatar doesn't use or declares with a different OSC type. Until the avatar is read, everything is sent."
    checked={app.config.osc.avatar_filter}
    onchange={(v) => app.updateConfig((c) => (c.osc.avatar_filter = v))}
  />
  <div class="srow">
    <div class="stext">
      <span class="slabel">Zone</span>
      <p class="shelp">What KittyTooth/Zone and zone triggers see right now.</p>
    </div>
    <div class="sctrl zone" class:idle={!live} style="--z: var(--zone-{zone})" data-testid="live-zone">
      <span class="zdot" aria-hidden="true"></span>
      <span class="mono">{live ? `zone ${zone} · ${ZONE_NAMES[zone].toLowerCase()}` : "no reading"}</span>
    </div>
  </div>

  {#if target}
    <div class="srow stacked">
      <div class="phead">
        <div class="stext">
          <span class="slabel">Parameters</span>
          <p class="shelp">
            {#if target.filtering}
              Live values sent to {target.name}. {skipped
                ? `${skipped} ${skipped === 1 ? "parameter isn't" : "parameters aren't"} on this avatar, so ${skipped === 1 ? "it's" : "they're"} skipped.`
                : "All of them are on this avatar."}
            {:else}
              Live values sent to {target.name}.
            {/if}
          </p>
        </div>
        {#if targets.length > 1}
          <Choice
            label="Target"
            value={target.id}
            options={targets.map((t) => ({ value: t.id, label: t.name }))}
            onchange={(v: string) => (pick = v)}
          />
        {/if}
      </div>
      <table class="params mono" aria-label="Parameters sent to {target.name}">
        <thead>
          <tr><th>parameter</th><th>type</th><th class="num">value</th><th>avatar</th></tr>
        </thead>
        <tbody>
          {#each rows as p (p.address)}
            {@const st = paramStatus(p)}
            <tr class:skipped={!p.sent}>
              <td class="addr" title={p.address}>{short(p.address)}</td>
              <td class="kind">{p.value.type}</td>
              <td class="num">{formatOscValue(p.value)}</td>
              <td><span class="tag {st.tone}" title={st.title}>{st.label}</span></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}

  {#if preview && preview.avatar_params.length}
    <details class="srow stacked all">
      <summary class="slabel">All {preview.avatar_params.length} parameters on this avatar</summary>
      <ul class="plist mono" aria-label="Parameters on this avatar">
        {#each preview.avatar_params as p (p.address)}
          <li class:used={used.has(p.address)}>
            <span class="addr" title={p.address}>{short(p.address)}</span><span class="kind">{p.kind}</span>
          </li>
        {/each}
      </ul>
    </details>
  {/if}
</div>

<style>
  .avid {
    margin-left: var(--s2);
    font-size: 11px;
    font-weight: 400;
    color: var(--muted);
    display: inline-block;
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: -2px;
  }
  .zone {
    gap: var(--s2);
    font-size: 12px;
    color: var(--text);
  }
  .zdot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--z);
    box-shadow: 0 0 0 4px color-mix(in srgb, var(--z) 22%, transparent);
    transition: background 300ms var(--settle);
  }
  .zone.idle {
    color: var(--muted);
  }
  .zone.idle .zdot {
    background: var(--slate-3);
    box-shadow: none;
  }
  .phead {
    display: flex;
    align-items: flex-start;
    gap: var(--s4);
    flex-wrap: wrap;
  }
  .params {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
  .params th {
    text-align: left;
    font-weight: 500;
    font-size: 11px;
    letter-spacing: 0.04em;
    color: var(--muted);
    padding: 0 var(--s3) var(--s2) 0;
    border-bottom: 1px solid var(--line-2);
  }
  .params td {
    padding: 5px var(--s3) 5px 0;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
    color: var(--body);
  }
  .params tr:last-child td {
    border-bottom: 0;
  }
  .params td.addr {
    color: var(--text);
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .params td.kind {
    color: var(--muted);
  }
  .params .num {
    text-align: right;
    min-width: 56px;
  }
  .params tr.skipped td {
    color: var(--muted);
  }
  .params tr.skipped td.addr {
    text-decoration: line-through;
    text-decoration-color: var(--slate-3);
  }
  .params .tag {
    height: 18px;
    font-size: 10.5px;
  }
  .all summary {
    cursor: pointer;
    list-style: none;
    display: flex;
    align-items: center;
    gap: var(--s2);
  }
  .all summary::-webkit-details-marker {
    display: none;
  }
  .all summary::before {
    content: "";
    width: 6px;
    height: 6px;
    border-right: 1.5px solid var(--muted);
    border-bottom: 1.5px solid var(--muted);
    transform: rotate(-45deg);
    transition: transform 200ms var(--settle);
  }
  .all[open] summary::before {
    transform: rotate(45deg);
  }
  .plist {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 2px var(--s4);
    font-size: 12px;
  }
  .plist li {
    display: flex;
    justify-content: space-between;
    gap: var(--s2);
    padding: 3px 0;
    color: var(--muted);
  }
  .plist li.used {
    color: var(--pink);
  }
  .plist .addr {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .plist .kind {
    color: var(--dim);
  }
</style>
