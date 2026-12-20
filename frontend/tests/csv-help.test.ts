import { describe, it, expect } from "vitest";
import { parseCsv } from "@/lib/csv";
import articles from "@/lib/help-articles.json";

describe("CSV import parser", () => {
  it("handles quotes, embedded commas/newlines, CRLF and BOM", () => {
    expect(parseCsv('\uFEFFfirst_name,email\r\n"Bo, Jr",bo@x.ie\r\n"Line\nTwo","q""uote@x.ie"\n')).toEqual([["first_name", "email"], ["Bo, Jr", "bo@x.ie"], ["Line\nTwo", 'q"uote@x.ie']]);
    expect(parseCsv("a,b\n1,")).toEqual([["a", "b"], ["1", ""]]);
  });
});

describe("help centre", () => {
  it("every article has a title, summary and body, and slugs are unique", () => {
    expect(articles.length).toBeGreaterThanOrEqual(17);
    expect(new Set(articles.map(a => a.slug)).size).toBe(articles.length);
    for (const a of articles) { expect(a.title.length).toBeGreaterThan(3); expect(a.summary.length).toBeGreaterThan(10); expect(a.body).toMatch(/^## /m); }
  });
});
