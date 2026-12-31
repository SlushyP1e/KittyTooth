import { describe, expect, it } from "vitest";
import { MOCK_AVATAR_PARAMS, previewParams } from "./mock-avatar";
import type { OscValue, ParamRole } from "../types";

describe("avatar preview", () => {
  it("marks a type mismatch as not sent when filtering is on", () => {
    const msgs = [
      ["/avatar/parameters/KittyTooth/Normalized", { type: "float", value: 0.5 }, "value"],
    ] as [string, OscValue, ParamRole][];
    const [p] = previewParams(msgs, MOCK_AVATAR_PARAMS, true, true);
    expect(p.sent).toBe(false);
  });
});
