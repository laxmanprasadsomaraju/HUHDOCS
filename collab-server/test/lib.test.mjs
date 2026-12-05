import { test } from "node:test";
import assert from "node:assert/strict";
import * as Y from "yjs";
import { seedFragment, fragmentToJSON, normalise } from "../lib.mjs";

const complex = { type: "doc", content: [
  { type: "heading", attrs: { level: 1, textAlign: "center" }, content: [{ type: "text", text: "Proposal" }] },
  { type: "paragraph", content: [{ type: "text", text: "Hello " }, { type: "text", text: "bold", marks: [{ type: "bold" }] }, { type: "text", text: " and ", marks: [] }, { type: "text", text: "styled", marks: [{ type: "textStyle", attrs: { color: "#ff0000", fontFamily: "Georgia, serif" } }, { type: "italic" }] }, { type: "variable", attrs: { name: "client.company" } }] },
  { type: "table", content: [{ type: "tableRow", content: [{ type: "tableHeader", attrs: { colspan: 2, rowspan: 1, colwidth: [120, 80] }, content: [{ type: "paragraph", content: [{ type: "text", text: "H" }] }] }] }] },
  { type: "pricingTable", attrs: { rows: [["Seat", "2", "€1", "€2"]], total: "€2", quote_id: "q" } },
  { type: "signatureField", attrs: { role: "Client", required: true } },
  { type: "columns", content: [{ type: "column", content: [{ type: "paragraph" }] }, { type: "column", content: [{ type: "taskList", content: [{ type: "taskItem", attrs: { checked: true }, content: [{ type: "paragraph", content: [{ type: "text", text: "done" }] }] }] }] }] },
] };

test("JSON → Yjs → JSON roundtrip keeps nodes, attrs and marks", () => {
  const d = new Y.Doc(); seedFragment(d, complex);
  assert.deepEqual(normalise(fragmentToJSON(d)), normalise(complex));
});
test("state survives encode/apply (persistence)", () => {
  const a = new Y.Doc(); seedFragment(a, complex);
  const b = new Y.Doc(); Y.applyUpdate(b, Y.encodeStateAsUpdate(a));
  assert.deepEqual(normalise(fragmentToJSON(b)), normalise(complex));
});
test("reseed replaces content in one transaction", () => {
  const d = new Y.Doc(); seedFragment(d, complex); let tx = 0; d.on("afterTransaction", () => tx++);
  seedFragment(d, { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "new" }] }] });
  assert.equal(tx, 1); assert.equal(fragmentToJSON(d).content.length, 1);
});
test("concurrent edits from two replicas converge", () => {
  const a = new Y.Doc(), b = new Y.Doc(); seedFragment(a, { type: "doc", content: [{ type: "paragraph", content: [{ type: "text", text: "base" }] }] }); Y.applyUpdate(b, Y.encodeStateAsUpdate(a));
  const ta = a.getXmlFragment("default").get(0).get(0), tb = b.getXmlFragment("default").get(0).get(0);
  ta.insert(0, "A-"); tb.insert(4, "-B");
  Y.applyUpdate(a, Y.encodeStateAsUpdate(b)); Y.applyUpdate(b, Y.encodeStateAsUpdate(a));
  assert.deepEqual(fragmentToJSON(a), fragmentToJSON(b)); assert.equal(fragmentToJSON(a).content[0].content[0].text, "A-base-B");
});
test("empty document", () => { const d = new Y.Doc(); seedFragment(d, { type: "doc", content: [] }); assert.deepEqual(fragmentToJSON(d), { type: "doc", content: [] }); });
