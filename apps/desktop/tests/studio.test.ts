import { describe, expect, it } from "vitest";
import { reorder } from "../src/pages/Lab";
import { decibels, formatTime, meterFraction } from "../src/ui";
import voices from "../../../presets/voices/factory.json";

describe("studio utilities",()=>{
  it("uses stable ordering and preserves the source chain",()=>{
    const source=["pitch","reverb","echo"];
    expect(reorder(source,0,2)).toEqual(["reverb","echo","pitch"]);
    expect(reorder(source,2,0)).toEqual(["echo","pitch","reverb"]);
    expect(reorder(source,-1,0)).toEqual(source);
    expect(source).toEqual(["pitch","reverb","echo"]);
  });

  it("formats measured level and time without invented idle values",()=>{
    expect(decibels(0)).toBe(-60);
    expect(decibels(0.5)).toBeCloseTo(-6.02,2);
    expect(meterFraction(1.3)).toBe(1);
    expect(formatTime(720,"de")).toBe("0,72 s");
  });

  it("ships 25 uniquely identified presets",()=>{
    expect(voices).toHaveLength(25);
    expect(new Set(voices.map(voice=>voice.id)).size).toBe(25);
  });
});
