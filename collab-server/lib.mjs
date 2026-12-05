// Schema-free conversion between ProseMirror JSON and the y-prosemirror Yjs encoding.
// Encoding (as used by y-prosemirror / @tiptap/extension-collaboration):
//   element node  -> Y.XmlElement(nodeName = node.type), attributes = node.attrs
//   text          -> Y.XmlText; marks become formatting attributes { [markType]: markAttrs | {} }
import * as Y from "yjs";
import { yXmlFragmentToProsemirrorJSON } from "y-prosemirror";

export const FIELD = "default";

function textNodes(children) {
  // consecutive text nodes go into one Y.XmlText
  const out = []; let run = null;
  for (const c of children || []) {
    if (c.type === "text") { if (!run) { run = []; out.push({ text: run }); } run.push(c); }
    else { run = null; out.push(c); }
  }
  return out;
}

function toY(node) {
  const el = new Y.XmlElement(node.type);
  for (const [k, v] of Object.entries(node.attrs || {})) if (v !== undefined && v !== null) el.setAttribute(k, v);
  const kids = textNodes(node.content).map(c => {
    if (c.text) {
      const t = new Y.XmlText(); let off = 0; const seen = new Set();
      for (const r of c.text) { for (const m of r.marks || []) seen.add(m.type); }
      for (const r of c.text) {
        // Y.XmlText.insert inherits neighbouring formatting unless every known mark is set explicitly.
        const fmt = {}; for (const k of seen) fmt[k] = null; for (const m of r.marks || []) fmt[m.type] = m.attrs || {};
        t.insert(off, r.text, fmt); off += r.text.length;
      }
      return t;
    }
    return toY(c);
  });
  if (kids.length) el.insert(0, kids);
  return el;
}

/** Replace the fragment's content with the given ProseMirror JSON document (one transaction). */
export function seedFragment(ydoc, json, origin = "seed") {
  const frag = ydoc.getXmlFragment(FIELD);
  ydoc.transact(() => {
    if (frag.length) frag.delete(0, frag.length);
    const kids = (json?.content || []).map(toY);
    if (kids.length) frag.insert(0, kids);
  }, origin);
}

export function fragmentToJSON(ydoc) {
  const j = yXmlFragmentToProsemirrorJSON(ydoc.getXmlFragment(FIELD));
  return { type: "doc", content: j.content || [] };
}

/** Normalise JSON for comparisons (drops null attrs and empty arrays). */
export function normalise(n) {
  if (Array.isArray(n)) return n.map(normalise);
  if (n && typeof n === "object") {
    const o = {};
    for (const [k, v] of Object.entries(n)) {
      if (v === null || v === undefined) continue;
      if (k === "attrs" && v && typeof v === "object") { const a = {}; for (const [ak, av] of Object.entries(v)) if (av !== null && av !== undefined) a[ak] = normalise(av); if (Object.keys(a).length) o.attrs = a; continue; }
      if (k === "marks" && Array.isArray(v)) { if (v.length) o.marks = v.map(normalise).sort((a, b) => a.type.localeCompare(b.type)); continue; }
      if (k === "content" && Array.isArray(v) && v.length === 0) continue;
      o[k] = normalise(v);
    }
    return o;
  }
  return n;
}
