import { describe, it, expect } from "vitest";
import { detectFields, TextRun } from "@/lib/pdf";

const run = (str: string, x: number, y: number, w = 0.2, h = 0.015): TextRun => ({ str, x, y, w, h });
const A4 = [595, 842] as const;

describe("detectFields", () => {
  it("turns text tags into typed fields with role and options", () => {
    const f = detectFields([
      run("{{Signature;role=Client}}", 0.1, 0.8),
      run("{{Plan;type=select;options=Basic|Pro}}", 0.1, 0.5),
      run("{{Start date}}", 0.5, 0.5),
      run("{{Agree;type=checkbox;required=false}}", 0.1, 0.6),
    ], ...A4);
    expect(f.map(x => x.kind)).toEqual(["signature", "dropdown", "text", "checkbox"]);
    expect(f[0].role).toBe("Client");
    expect(f[1].options).toEqual(["Basic", "Pro"]);
    expect(f[1].label).toBe("Plan");
    expect(f[3].required).toBe(false);
    expect(f.every(x => x.source === "tag")).toBe(true);
  });

  it("infers the kind from a tag's name", () => {
    const f = detectFields([run("{{Email}}", 0.1, 0.1), run("{{Phone}}", 0.1, 0.2), run("{{Initials}}", 0.1, 0.3)], ...A4);
    expect(f.map(x => x.kind)).toEqual(["email", "phone", "initials"]);
  });

  it("places fields next to labels and over underscore lines", () => {
    const f = detectFields([run("Signature:", 0.1, 0.7, 0.1), run("Date: __________", 0.5, 0.7, 0.2), run("Company", 0.1, 0.4, 0.1), run("____________", 0.25, 0.4, 0.2)], ...A4);
    const sig = f.find(x => x.kind === "signature")!; expect(sig.source).toBe("label"); expect(sig.x).toBeGreaterThan(0.2);
    const date = f.find(x => x.kind === "date")!; expect(date.x).toBeGreaterThan(0.5); expect(date.x).toBeLessThan(0.7);
    const line = f.find(x => x.source === "line")!; expect(line.kind).toBe("text"); expect(line.label).toBe("Company");
  });

  it("ignores ordinary prose and keeps every field on the page", () => {
    const f = detectFields([run("The signature of the parties is required by law.", 0.1, 0.3, 0.6), run("Name:", 0.92, 0.99, 0.05)], ...A4);
    expect(f.every(x => x.x + x.w <= 1.0001 && x.y >= 0)).toBe(true);
    expect(f.find(x => x.label === "Signature")).toBeUndefined();
  });
});
