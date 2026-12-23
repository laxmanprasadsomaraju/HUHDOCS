import { describe, it, expect } from "vitest";
import { newBlock, insertAt, move, duplicate, remove, lint, summary, PALETTE } from "@/lib/email-blocks";
import { zonedToUtcIso, utcToZonedLocal } from "@/lib/tz";

describe("email builder model", () => {
  it("creates every palette block with defaults and unique ids", () => {
    const bs = PALETTE.map(p => newBlock(p.type));
    expect(new Set(bs.map(b => b.id)).size).toBe(bs.length);
    expect(bs.find(b => b.type === "text")!.props.content.type).toBe("doc");
  });
  it("inserts, moves (drag semantics), duplicates and removes", () => {
    const [a, b, c] = ["heading", "text", "button"].map(t => newBlock(t as any));
    let l = insertAt(insertAt([a, c], 1, b), 99, newBlock("divider"));
    expect(l.map(x => x.type)).toEqual(["heading", "text", "button", "divider"]);
    expect(move(l, 0, 3).map(x => x.type)).toEqual(["text", "button", "heading", "divider"]); // dropped before index 3
    expect(move(l, 3, 0).map(x => x.type)).toEqual(["divider", "heading", "text", "button"]);
    l = duplicate(l, 1); expect(l[2].type).toBe("text"); expect(l[2].id).not.toBe(l[1].id);
    l[2].props.content.content[0].content[0].text = "changed"; expect(summary(l[1])).not.toContain("changed"); // deep copy
    expect(remove(l, 0).length).toBe(4);
  });
  it("lints blocks that would send broken", () => {
    const btn = newBlock("button"); const img = newBlock("image"); const doc = newBlock("document");
    expect(lint({ blocks: [] })).toEqual(["The email is empty."]);
    const issues = lint({ blocks: [btn, img, doc] });
    expect(issues.join(" ")).toMatch(/button needs a full https/); expect(issues.join(" ")).toMatch(/https image/); expect(issues.join(" ")).toMatch(/choose which document/);
    btn.props.url = "https://acme.example/x"; img.props.src = "https://cdn.acme.example/a.png"; img.props.alt = "Team"; doc.props.document_id = "d1";
    expect(lint({ blocks: [btn, img, doc] })).toEqual([]);
  });
});

describe("schedule time zones", () => {
  it("converts wall-clock time in a zone to UTC across DST", () => {
    expect(zonedToUtcIso("2027-01-15T09:30", "Europe/Dublin")).toBe("2027-01-15T09:30:00.000Z");
    expect(zonedToUtcIso("2027-07-15T09:30", "Europe/Dublin")).toBe("2027-07-15T08:30:00.000Z");
    expect(zonedToUtcIso("2027-07-15T09:30", "America/New_York")).toBe("2027-07-15T13:30:00.000Z");
    expect(zonedToUtcIso("2027-03-01T18:00", "Asia/Kolkata")).toBe("2027-03-01T12:30:00.000Z");
    expect(utcToZonedLocal("2027-07-15T08:30:00.000Z", "Europe/Dublin")).toBe("2027-07-15T09:30");
  });
});
