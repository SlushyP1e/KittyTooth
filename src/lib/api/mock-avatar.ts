// The browser demo's VRChat avatar and parameter preview. Mirrors the Rust presets closely
// enough to show the OSC page's avatar section; the Rust code is the source of truth.
import type { AvatarParam, OscTarget, OscValue, ParamRole, PreviewParam, Trigger, ValueKind } from "../types";
import { normalizeOscAddress } from "../format";
import { PRESET_DEFAULT_RANGE } from "../defaults";

const P = "/avatar/parameters/";

/** A demo avatar: VRChat built-ins, part of the KittyTooth preset (Normalized declared as an
 * Int to show a type mismatch) and the KittyTooth/Blush bool a first trigger suggests. */
export const MOCK_AVATAR_ID = "avtr_6f1c0de5-2b7a-4c11-9a3e-kittytooth00";
export const MOCK_AVATAR_PARAMS: AvatarParam[] = (
  [
    ["AFK", "bool"],
    ["GestureLeft", "int"],
    ["GestureRight", "int"],
    ["Grounded", "bool"],
    ["KittyTooth/Beat", "bool"],
    ["KittyTooth/Blush", "bool"],
    ["KittyTooth/Connected", "bool"],
    ["KittyTooth/HR", "int"],
    ["KittyTooth/Normalized", "int"],
    ["KittyTooth/Zone", "int"],
    ["Upright", "float"],
    ["VRMode", "int"],
    ["Viseme", "int"],
  ] as [string, ValueKind][]
).map(([name, kind]) => ({ address: P + name, kind }));

export interface MockValues {
  connected: boolean;
  hr: number;
  zone: number;
  maxHr: number;
  hrvMs: number | null;
  battery: number | null;
  beatToggle: boolean;
  beatPulse: boolean;
  alert: number;
}

const int = (v: number): OscValue => ({ type: "int", value: Math.round(v) });
const float = (v: number): OscValue => ({ type: "float", value: v });
const bool = (v: boolean): OscValue => ({ type: "bool", value: v });

type Msg = [string, OscValue, ParamRole];

/** The messages a target's preset sends, like `presets::messages` in Rust. */
export function presetMessages(t: OscTarget, v: MockValues): Msg[] {
  const [lo, hi] = t.range ?? PRESET_DEFAULT_RANGE[t.preset];
  const norm = Math.min(1, Math.max(0, (v.hr - lo) / (hi - lo)));
  const ones = v.hr % 10;
  const tens = Math.floor(v.hr / 10) % 10;
  const hundreds = Math.floor(v.hr / 100);
  const hrv = v.hrvMs == null ? 0 : Math.min(1, v.hrvMs / 200);
  switch (t.preset) {
    case "kitty_tooth": {
      const k = P + "KittyTooth/";
      const m: Msg[] = [
        [k + "Connected", bool(v.connected), "connection"],
        [k + "HR", int(v.hr), "value"],
        [k + "Normalized", float(norm), "value"],
        [k + "Percent", float(Math.min(1, v.hr / v.maxHr)), "value"],
        [k + "Ones", int(ones), "value"],
        [k + "Tens", int(tens), "value"],
        [k + "Hundreds", int(hundreds), "value"],
        [k + "Zone", int(v.zone), "value"],
        [k + "HRV", float(hrv), "value"],
        [k + "Beat", bool(v.beatToggle), "beat"],
        [k + "BeatPulse", bool(v.beatPulse), "beat"],
        [k + "Alert", int(v.alert), "value"],
      ];
      if (v.battery != null) m.push([k + "Battery", float(v.battery / 100), "value"]);
      return m;
    }
    case "hr_to_vrchat":
      return [
        [P + "isHRConnected", bool(v.connected), "connection"],
        [P + "isHRActive", bool(v.connected), "connection"],
        [P + "HR", int(Math.min(255, v.hr)), "value"],
        [P + "onesHR", int(ones), "value"],
        [P + "tensHR", int(tens), "value"],
        [P + "hundredsHR", int(hundreds), "value"],
        [P + "HRPercent", float(norm), "value"],
        [P + "FullHRPercent", float(2 * norm - 1), "value"],
        [P + "isHRBeat", bool(v.beatPulse), "beat"],
        [P + "HeartBeatToggle", bool(v.beatToggle), "beat"],
      ];
    case "iron_heart": {
      const m: Msg[] = [
        [P + "isHRConnected", bool(v.connected), "connection"],
        [P + "isHRReconnecting", bool(false), "connection"],
        [P + "HR", int(Math.min(255, v.hr)), "value"],
        [P + "floatHR", float((2 * Math.min(255, v.hr)) / 255 - 1), "value"],
        [P + "isHRBeat", bool(v.beatPulse), "beat"],
        [P + "HeartBeatToggle", bool(v.beatToggle), "beat"],
        [P + "HRTwitchUp", bool(false), "beat"],
        [P + "HRTwitchDown", bool(false), "beat"],
        [P + "HRActivity", int(0), "value"],
      ];
      if (v.battery != null) {
        m.push([P + "HRBattery", int(v.battery), "value"]);
        m.push([P + "HRBatteryFloat", float(v.battery / 100), "value"]);
      }
      return m;
    }
    case "vrcosc": {
      const k = P + "VRCOSC/Heartrate/";
      return [
        [k + "Enabled", bool(v.connected), "connection"],
        [k + "Connected", bool(v.connected), "connection"],
        [k + "Value", int(v.hr), "value"],
        [k + "Normalised", float(norm), "value"],
        [k + "Average", int(v.hr), "value"],
        [k + "Units", float(ones / 10), "value"],
        [k + "Tens", float(tens / 10), "value"],
        [k + "Hundreds", float(hundreds / 10), "value"],
        [k + "Beat", bool(v.beatToggle), "beat"],
      ];
    }
    case "custom":
      return t.custom.flatMap((c): Msg[] => {
        const address = normalizeOscAddress(c.address);
        if (!address) return [];
        const value = c.kind === "bool" ? bool(false) : c.kind === "int" ? int(0) : float(0);
        return [[address, value, c.metric === "connected" ? "connection" : "value"]];
      });
  }
}

/** Trigger messages, like `triggers::messages` in Rust. */
export function triggerMessages(triggers: Trigger[], states: boolean[]): Msg[] {
  return triggers.flatMap((t, i): Msg[] => {
    const address = t.enabled ? normalizeOscAddress(t.address) : null;
    return address ? [[address, bool(!!states[i]), "trigger"]] : [];
  });
}

/** Matches messages against the avatar, like the engine's preview. */
export function previewParams(msgs: Msg[], avatar: AvatarParam[] | null, vrchat: boolean, filtering: boolean): PreviewParam[] {
  const kinds = new Map(avatar?.map((p) => [p.address, p.kind]));
  return msgs.map(([address, value, role]) => {
    const avatarParameter = vrchat && address.startsWith(P);
    const onAvatar = avatar && avatarParameter ? kinds.has(address) : null;
    const avatarKind = kinds.get(address) ?? null;
    const typeMatches = avatarKind !== null && value.type === avatarKind;
    return {
      address,
      value,
      role,
      on_avatar: onAvatar,
      avatar_kind: avatarKind,
      sent: !(filtering && avatarParameter && !typeMatches),
    };
  });
}
