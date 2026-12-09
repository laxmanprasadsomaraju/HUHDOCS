// @vitest-environment happy-dom
import { describe, it, expect, beforeEach } from "vitest";
import { Editor } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import { TrackChanges, listChanges } from "../components/editor/track";

const P = (text: string) => ({ type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text }] }] });
function make(user = { id: "u1", name: "Aoife" }, text = "The fee is 100 EUR.") {
  const ed = new Editor({ extensions: [StarterKit, TrackChanges.configure({ user })], content: P(text) });
  (ed.storage as any).trackChanges.user = user;
  return ed;
}
const typeAt = (ed: Editor, pos: number, t: string) => ed.chain().setTextSelection(pos).insertContent(t).run();
const marksOf = (ed: Editor) => { const out: { text: string; marks: string[] }[] = []; ed.state.doc.descendants(n => { if (n.isText) out.push({ text: n.text!, marks: n.marks.map(m => m.type.name) }); return true; }); return out; };

describe("track changes (suggesting mode)", () => {
  let ed: Editor;
  beforeEach(() => { ed = make(); ed.commands.setSuggesting(true); });

  it("marks typed text as an insertion with author", () => {
    typeAt(ed, 12, "1,"); // "The fee is 1,100 EUR."
    expect(ed.state.doc.textContent).toBe("The fee is 1,100 EUR.");
    const c = listChanges(ed.state.doc); expect(c).toHaveLength(1);
    expect(c[0]).toMatchObject({ type: "insertion", text: "1,", author: "Aoife", authorId: "u1" });
  });

  it("typing character by character is one insertion change", () => {
    for (const [i, ch] of [..."1,"].entries()) typeAt(ed, 12 + i, ch);
    const c = listChanges(ed.state.doc); expect(c).toHaveLength(1); expect(c[0].text).toBe("1,");
    let n = 0; ed.state.doc.descendants(x => { if (x.isText && x.marks.some(m => m.type.name === "insertion")) n++; return true; }); expect(n).toBe(1);
  });

  it("keeps deleted text as a struck-through deletion", () => {
    ed.chain().setTextSelection({ from: 12, to: 15 }).deleteSelection().run(); // delete "100"
    expect(ed.state.doc.textContent).toBe("The fee is 100 EUR.");
    const c = listChanges(ed.state.doc); expect(c).toHaveLength(1); expect(c[0]).toMatchObject({ type: "deletion", text: "100" });
  });

  it("repeated Backspace forms one deletion change and moves the caret", () => {
    ed.chain().setTextSelection(15).run(); // after "100"
    for (let i = 0; i < 3; i++) ed.view.someProp("handleKeyDown", f => f(ed.view, new KeyboardEvent("keydown", { key: "Backspace" }))) || ed.commands.deleteRange({ from: ed.state.selection.from - 1, to: ed.state.selection.from });
    expect(ed.state.doc.textContent).toBe("The fee is 100 EUR.");
    const c = listChanges(ed.state.doc); expect(c).toHaveLength(1); expect(c[0]).toMatchObject({ type: "deletion", text: "100" });
    expect(ed.state.selection.from).toBe(12);
  });

  it("replacing a selection records a deletion and an insertion", () => {
    ed.chain().setTextSelection({ from: 12, to: 15 }).insertContent("250").run();
    expect(ed.state.doc.textContent).toBe("The fee is 100250 EUR.");
    const types = listChanges(ed.state.doc).map(c => `${c.type}:${c.text}`).sort(); expect(types).toEqual(["deletion:100", "insertion:250"]);
  });

  it("deleting your own pending insertion removes it outright", () => {
    typeAt(ed, 12, "XY");
    ed.chain().setTextSelection({ from: 12, to: 14 }).deleteSelection().run();
    expect(ed.state.doc.textContent).toBe("The fee is 100 EUR."); expect(listChanges(ed.state.doc)).toHaveLength(0);
  });

  it("accept and reject act on one change at a time", () => {
    typeAt(ed, 12, "1,"); ed.chain().setTextSelection({ from: 18, to: 21 }).deleteSelection().run(); // delete "EUR"
    const [a, b] = listChanges(ed.state.doc);
    const ins = [a, b].find(c => c.type === "insertion")!, del = [a, b].find(c => c.type === "deletion")!;
    ed.commands.rejectChange(ins.id); expect(ed.state.doc.textContent).toBe("The fee is 100 EUR.");
    expect(listChanges(ed.state.doc)).toHaveLength(1);
    ed.commands.acceptChange(del.id); expect(ed.state.doc.textContent).toBe("The fee is 100 .");
    expect(listChanges(ed.state.doc)).toHaveLength(0);
  });

  it("accept all / reject all", () => {
    typeAt(ed, 12, "1,"); ed.chain().setTextSelection({ from: 1, to: 4 }).deleteSelection().run();
    const snapshot = ed.getJSON();
    ed.commands.acceptAll(); expect(ed.state.doc.textContent).toBe(" fee is 1,100 EUR."); expect(listChanges(ed.state.doc)).toHaveLength(0);
    ed.commands.setContent(snapshot); ed.commands.rejectAll(); expect(ed.state.doc.textContent).toBe("The fee is 100 EUR.");
  });

  it("a second author's edit is a separate change; editing is untracked when suggesting is off", () => {
    typeAt(ed, 12, "1,");
    (ed.storage as any).trackChanges.user = { id: "u2", name: "Brian" };
    typeAt(ed, 1, "Note: ");
    const c = listChanges(ed.state.doc); expect(new Set(c.map(x => x.author))).toEqual(new Set(["Aoife", "Brian"]));
    ed.commands.setSuggesting(false); typeAt(ed, 1, "!");
    expect(listChanges(ed.state.doc)).toHaveLength(2);
    expect(marksOf(ed)[0]).toEqual({ text: "!", marks: [] });
  });

  it("comment anchors attach to a range and can be removed", () => {
    ed.commands.setSuggesting(false);
    ed.chain().setTextSelection({ from: 5, to: 8 }).addCommentAnchor("c-1").run();
    expect(marksOf(ed).find(m => m.marks.includes("commentAnchor"))?.text).toBe("fee");
    ed.commands.removeCommentAnchor("c-1"); expect(marksOf(ed).some(m => m.marks.includes("commentAnchor"))).toBe(false);
  });
});

describe("DOCX tracked changes round into suggestion marks", () => {
  it("parses <ins>/<del data-change> from the DOCX importer as pending suggestions", () => {
    const html = '<p>The monthly fee is <del data-change="deletion" data-change-id="docx-del-1" data-author="Ann Buyer" data-at="t">100</del><ins data-change="insertion" data-change-id="docx-ins-2" data-author="Ann Buyer" data-at="t">120</ins> EUR.</p>';
    const ed = new Editor({ extensions: [StarterKit, TrackChanges.configure({ user: { id: "me", name: "Me" } })], content: html });
    const ch = listChanges(ed.state.doc);
    expect(ch.map((c: any) => [c.type, c.text, c.author])).toEqual([["deletion", "100", "Ann Buyer"], ["insertion", "120", "Ann Buyer"]]);
  });
});
