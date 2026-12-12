import { describe, expect, it } from "vitest";
import {
  clampInt,
  formatInterval,
  formatLatency,
  formatOscValue,
  paramStatus,
  connectionStatus,
  formatBpm,
  formatClock,
  formatDuration,
  formatMs,
  isValidHost,
  isValidPort,
  normalizeOscAddress,
  renderChatbox,
  rssiBars,
  rssiLabel,
  steamVrStatus,
  timeAgo,
  zoneName,
} from "./format";
import { emptySnapshot } from "./defaults";

describe("steamVrStatus", () => {
  it("explains each state", () => {
    const s = (state: Parameters<typeof steamVrStatus>[0]["state"], message: string | null = null) =>
      steamVrStatus({ state, version: "2.15.6", message });
    expect(s("not_running")).toMatchObject({ label: "SteamVR not running", tone: "off" });
    expect(s("not_installed").label).toBe("SteamVR not found");
    expect(s("connected")).toMatchObject({ tone: "ok", help: "SteamVR 2.15.6" });
    expect(s("connected", "The overlay could not be shown")).toMatchObject({
      tone: "warn",
      help: "The overlay could not be shown KittyTooth keeps trying.",
    });
    expect(s("error", "Boom.").help).toBe("Boom. KittyTooth keeps trying.");
    expect(s("off").tone).toBe("off");
  });
});

describe("formatting", () => {
  it("formats bpm and ms with placeholders", () => {
    expect(formatBpm(72.4)).toBe("72");
    expect(formatBpm(72.5)).toBe("73");
    expect(formatBpm(null)).toBe("--");
    expect(formatBpm(undefined)).toBe("--");
    expect(formatBpm(NaN)).toBe("--");
    expect(formatMs(41.6)).toBe("42");
    expect(formatMs(null)).toBe("--");
  });

  it("formats relative time", () => {
    const now = 1_000_000;
    expect(timeAgo(now, now)).toBe("just now");
    expect(timeAgo(now - 5_000, now)).toBe("5 s ago");
    expect(timeAgo(now - 3 * 60_000, now)).toBe("3 min ago");
    expect(timeAgo(now - 2 * 3_600_000, now)).toBe("2 h ago");
    expect(timeAgo(now + 5000, now)).toBe("just now");
  });

  it("maps RSSI to bars", () => {
    expect(rssiBars(-50)).toBe(4);
    expect(rssiBars(-65)).toBe(3);
    expect(rssiBars(-75)).toBe(2);
    expect(rssiBars(-85)).toBe(1);
    expect(rssiBars(-99)).toBe(0);
    expect(rssiBars(null)).toBe(0);
    expect(rssiLabel(-50)).toBe("Excellent");
  });

  it("names and colors zones, clamped", () => {
    expect(zoneName(0)).toBe("Rest");
    expect(zoneName(3)).toBe("Aerobic");
    expect(zoneName(9)).toBe("Max");
    expect(zoneName(-2)).toBe("Rest");
  });

  it("formats durations and clock times", () => {
    expect(formatDuration(65)).toBe("1:05");
    expect(formatDuration(3725)).toBe("1:02:05");
    expect(formatClock(new Date(2026, 0, 1, 9, 5, 7, 42).getTime())).toBe("09:05:07.042");
  });
});

describe("validation", () => {
  it("normalizes OSC addresses like the Rust side", () => {
    expect(normalizeOscAddress("HR")).toBe("/avatar/parameters/HR");
    expect(normalizeOscAddress(" Foo/Bar ")).toBe("/avatar/parameters/Foo/Bar");
    expect(normalizeOscAddress("/custom/addr")).toBe("/custom/addr");
    for (const bad of ["", "  ", "has space", "/a//b", "/a/", "a#b", "x*", "a,b", "q?", "[x]", "{y}"]) {
      expect(normalizeOscAddress(bad), bad).toBeNull();
    }
  });

  it("validates hosts and ports", () => {
    expect(isValidHost("127.0.0.1")).toBe(true);
    expect(isValidHost("192.168.1.255")).toBe(true);
    expect(isValidHost("256.1.1.1")).toBe(false);
    expect(isValidHost("localhost")).toBe(true);
    expect(isValidHost("my-pc.local")).toBe(true);
    expect(isValidHost("::1")).toBe(true);
    expect(isValidHost("bad host")).toBe(false);
    expect(isValidHost("")).toBe(false);
    expect(isValidPort(9000)).toBe(true);
    expect(isValidPort(0)).toBe(false);
    expect(isValidPort(65536)).toBe(false);
    expect(isValidPort(90.5)).toBe(false);
  });

  it("reads number inputs as whole numbers in range", () => {
    expect(clampInt("150.5", 0, 10_000, 1000)).toBe(151);
    expect(clampInt("70000", 1024, 65535, 9010)).toBe(65535);
    expect(clampInt("-3", 1, 20, 20)).toBe(1);
    expect(clampInt("", 2, 60, 5)).toBe(5);
    expect(clampInt("abc", 2, 60, 5)).toBe(5);
    expect(clampInt(" 12 ", 2, 60, 5)).toBe(12);
    expect(clampInt(0, 0, 10_000, 1000)).toBe(0);
    expect(clampInt(Number.NaN, 0, 300, 40)).toBe(40);
  });
});

describe("status and chatbox", () => {
  it("describes connection status", () => {
    const s = emptySnapshot();
    expect(connectionStatus(s)).toEqual({ label: "Not connected", tone: "off" });
    expect(connectionStatus({ ...s, state: "connected" }).tone).toBe("ok");
    expect(connectionStatus({ ...s, state: "no_data", contact: "not_detected" }).label).toBe("No skin contact");
    expect(connectionStatus({ ...s, state: "reconnecting" }).label).toBe("Reconnecting");
    expect(
      connectionStatus({ ...s, state: "reconnecting", error: { code: "x", title: "", message: "", fix: "" } }).tone,
    ).toBe("error");
    expect(connectionStatus({ ...s, test_sweep: true }).label).toBe("Test sweep");
  });

  it("renders the chatbox preview like the Rust template", () => {
    const s = { ...emptySnapshot(), bpm: 72, hrv_ms: 42.6, zone: 1, battery: 90 };
    s.stats = { min: 60, max: 120, avg: 80.4, samples: 3 };
    expect(renderChatbox("{hr} bpm {heart}", s, true)).toBe("72 bpm ❤️");
    expect(renderChatbox("{min}/{avg}/{max} hrv {hrv} z{zone} {battery}%", s)).toBe("60/80/120 hrv 43 z1 90%");
    expect(renderChatbox("x".repeat(300), s)).toHaveLength(144);
  });
});

describe("sources", () => {
  it("lists what a source can't provide", async () => {
    const { missingFeatures, SOURCE_INFO, SOURCE_ORDER } = await import("./format");
    expect(missingFeatures({ rr: true, battery: true, contact: true })).toEqual([]);
    expect(missingFeatures({ rr: false, battery: true, contact: false })).toEqual(["hrv", "skin contact"]);
    expect(SOURCE_ORDER.map((k) => SOURCE_INFO[k].tag)).toEqual(["ble", "ant", "pulsoid", "hyperate", "osc", "demo"]);
  });
});

describe("avatar preview", () => {
  const base = { address: "/avatar/parameters/KittyTooth/HR", role: "value" as const, avatar_kind: null };
  it("formats OSC values", () => {
    expect(formatOscValue({ type: "int", value: 72 })).toBe("72");
    expect(formatOscValue({ type: "float", value: 0.53125 })).toBe("0.53");
    expect(formatOscValue({ type: "bool", value: true })).toBe("true");
  });
  it("explains how a parameter matches the avatar", () => {
    const v = { type: "int" as const, value: 72 };
    expect(paramStatus({ ...base, value: v, on_avatar: true, avatar_kind: "int", sent: true }).tone).toBe("ok");
    const mismatch = paramStatus({ ...base, value: v, on_avatar: true, avatar_kind: "float", sent: true });
    expect([mismatch.label, mismatch.tone]).toEqual(["avatar: float", "warn"]);
    expect(paramStatus({ ...base, value: v, on_avatar: false, sent: false }).label).toBe("skipped");
    expect(paramStatus({ ...base, value: v, on_avatar: false, sent: true }).tone).toBe("warn");
    expect(paramStatus({ ...base, value: v, on_avatar: null, sent: true }).label).toBe("sent");
  });
});

describe("response rate", () => {
  it("formats the reading interval and latency", () => {
    expect(formatInterval(250)).toBe("250 ms");
    expect(formatInterval(1000)).toBe("1.0 s");
    expect(formatInterval(5240)).toBe("5.2 s");
    expect(formatLatency(420)).toBe("<1 ms");
    expect(formatLatency(2600)).toBe("3 ms");
  });
});
