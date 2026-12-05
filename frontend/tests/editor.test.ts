import { describe, it, expect } from "vitest";
import { getSchema } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { findMatches } from "../components/editor/search";
import { validateField, quoteToPricing, MERGE_FIELDS } from "../components/editor/nodes";
import { pageDims, BLOCKS } from "../components/Editor";

const schema = getSchema([StarterKit]);
const doc = (json: any) => schema.nodeFromJSON(json);
const d1 = doc({ type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "Beta and beta" }] }, { type: "paragraph", content: [{ type: "text", text: "BETA", marks: [{ type: "bold" }] }, { type: "text", text: "max" }] }] });

describe("search", () => {
  it("finds case-insensitively across blocks", () => { expect(findMatches(d1, "beta").length).toBe(3); });
  it("respects case sensitivity", () => { expect(findMatches(d1, "beta", true).length).toBe(1); });
  it("maps positions to document text", () => { for (const m of findMatches(d1, "beta")) expect(d1.textBetween(m.from, m.to).toLowerCase()).toBe("beta"); });
  it("matches across mark boundaries", () => { const m = findMatches(d1, "betamax"); expect(m.length).toBe(1); expect(d1.textBetween(m[0].from, m[0].to)).toBe("BETAmax"); });
  it("empty term yields nothing", () => { expect(findMatches(d1, "")).toEqual([]); });
  it("no overlap for repeated chars", () => { const d = doc({ type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "aaaa" }] }] }); expect(findMatches(d, "aa").length).toBe(2); });
});

describe("field validation", () => {
  it("requires a label", () => expect(validateField({ label: " ", kind: "text" })).toMatch(/Label/));
  it("dropdown needs two options", () => { expect(validateField({ label: "x", kind: "dropdown", options: "A" })).toMatch(/two options/); expect(validateField({ label: "x", kind: "dropdown", options: "A, B" })).toBeNull(); });
  it("text field ok", () => expect(validateField({ label: "PO", kind: "text" })).toBeNull());
});

describe("pricing table from quote", () => {
  it("uses engine output only", () => {
    const r = quoteToPricing({ id: "q1", number: "Q-1", status: "approved", currency: "EUR", output: { engine_version: "cpq-1.1.0", grand_total: "1230.00", lines: [{ name: "Seat", quantity: 10, unit_price: "100.00", line_total: "1000.00" }, { name: "Training", quantity: 1, unit_price: "0", line_total: "0", optional: true }] } });
    expect(r.rows[0][0]).toBe("Seat"); expect(r.rows[0][1]).toBe("10"); expect(r.total).toContain("1,230.00"); expect(r.optional).toEqual(["Training"]); expect(r.note).toContain("cpq-1.1.0"); expect(r.quote_id).toBe("q1");
  });
});

describe("page geometry", () => {
  it("A4 portrait", () => { const d = pageDims({ size: "A4" }); expect(Math.round(d.w)).toBe(794); expect(Math.round(d.h)).toBe(1123); });
  it("landscape swaps", () => { const d = pageDims({ size: "Letter", orientation: "landscape" }); expect(d.w).toBeGreaterThan(d.h); expect(Math.round(d.h)).toBe(816); });
});

describe("block catalogue", () => {
  it("every block has a unique key and valid node JSON", () => {
    const keys = BLOCKS.map(b => b.key); expect(new Set(keys).size).toBe(keys.length);
    for (const b of BLOCKS) expect(typeof b.content.type).toBe("string");
  });
  it("covers the business blocks", () => { for (const t of ["signatureField", "initialsField", "formField", "pricingTable", "paymentBlock", "approvalBlock", "conditional", "coverPage", "sectionBreak"]) expect(JSON.stringify(BLOCKS)).toContain(`"${t}"`); });
  it("merge fields include CRM fields", () => { expect(MERGE_FIELDS).toEqual(expect.arrayContaining(["client.company", "deal.amount", "quote.total"])); });
});
