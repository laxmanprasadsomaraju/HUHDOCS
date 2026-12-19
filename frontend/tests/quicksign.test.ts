import { describe, it, expect } from "vitest";
import { classify, assignRole, overlaps } from "@/components/quicksign/autodetect";
import { apiValues, filled } from "@/components/pdf/PdfSigner";
import { FIELD_SIZE, FIELD_LABEL, OPTION_KINDS } from "@/lib/pdf";

describe("Quick Sign autodetect", () => {
  it("classifies labels into field types", () => {
    expect(classify("Signature:").kind).toBe("signature");
    expect(classify("Sign here").kind).toBe("signature");
    expect(classify("Date signed").kind).toBe("date");
    expect(classify("Full name").kind).toBe("name");
    expect(classify("Print name ____").kind).toBe("name");
    expect(classify("E-mail").kind).toBe("email");
    expect(classify("Mobile").kind).toBe("phone");
    expect(classify("Initials").kind).toBe("initials");
    expect(classify("Day rate (EUR)").kind).toBe("number");
    expect(classify("Company legal name")).toEqual({ kind: "text", label: "Company legal name" });
    expect(classify("PO reference")).toEqual({ kind: "text", label: "PO reference" });
    expect(classify("").label).toBe("Text");
  });
  it("assigns a field to the party whose heading is above its column", () => {
    const heads = [{ role: "Client", x: 0.09, y: 0.27, page: 1 }, { role: "Studio", x: 0.53, y: 0.27, page: 1 }];
    expect(assignRole({ page: 1, x: 0.1, y: 0.4, w: 0.3, h: 0.03 }, heads, ["Client", "Studio"], "Client")).toBe("Client");
    expect(assignRole({ page: 1, x: 0.55, y: 0.4, w: 0.3, h: 0.03 }, heads, ["Client", "Studio"], "Client")).toBe("Studio");
    // no heading: left/right halves for two parties, else the active party
    expect(assignRole({ page: 2, x: 0.6, y: 0.4, w: 0.2, h: 0.03 }, heads, ["Client", "Studio"], "Client")).toBe("Studio");
    expect(assignRole({ page: 2, x: 0.6, y: 0.4, w: 0.2, h: 0.03 }, [], ["Only"], "Only")).toBe("Only");
  });
  it("detects overlap per page", () => {
    const a = { page: 1, x: 0.1, y: 0.1, w: 0.2, h: 0.05 };
    expect(overlaps(a, { ...a, x: 0.25 })).toBe(true);
    expect(overlaps(a, { ...a, x: 0.31 })).toBe(false);
    expect(overlaps(a, { ...a, page: 2 })).toBe(false);
  });
});

describe("Quick Sign field types", () => {
  it("every kind has a default size and label", () => {
    for (const k of ["number", "phone", "multiple", "image", "stamp", "file"] as const) { expect(FIELD_SIZE[k][0]).toBeGreaterThan(10); expect(FIELD_LABEL[k]).toBeTruthy(); }
    expect(OPTION_KINDS).toContain("multiple");
  });
  it("signer values convert to the API shape", () => {
    const base = { label: "x", required: true, options: ["A", "B"], page: 1, x: 0, y: 0, w: 0.1, h: 0.1, font_size: 11, recipient_id: "r" };
    const fields: any[] = [{ ...base, id: "m", kind: "multiple" }, { ...base, id: "f", kind: "file" }, { ...base, id: "t", kind: "text" }];
    const out = apiValues(fields, { m: '["A","B"]', f: '{"name":"a.pdf","data":"data:application/pdf;base64,AA=="}', t: "hi" });
    expect(out).toEqual({ m: ["A", "B"], f: { name: "a.pdf", data: "data:application/pdf;base64,AA==" }, t: "hi" });
    expect(filled(fields[0], { m: "[]" }, null, "", fields)).toBe(false);
    expect(filled(fields[0], { m: '["A"]' }, null, "", fields)).toBe(true);
  });
});
