// Suggestion mode / track changes, range-anchored comments — an independent MIT implementation on
// ProseMirror marks (no commercial Tiptap extension). Works with Yjs collaboration because the
// changes are ordinary marks in the shared document.
//
// While suggesting, every local edit is rewritten in appendTransaction:
//   * inserted text gets an `insertion` mark {id, author, authorId, at}
//   * deleted inline text is put back with a `deletion` mark (shown struck through)
//   * deleting your own pending insertion really removes it
// Accept/reject work per change id (or all). Remote (Yjs) and programmatic transactions are skipped.
import { Extension, Mark, mergeAttributes } from "@tiptap/core";
import { Plugin, PluginKey, TextSelection } from "@tiptap/pm/state";
import { ReplaceStep } from "@tiptap/pm/transform";
import { Fragment, Node as PMNode } from "@tiptap/pm/model";

export type TrackUser = { id: string; name: string };
export type Change = { id: string; type: "insertion" | "deletion"; author: string; authorId: string; at: string; text: string; from: number; to: number };
const SKIP = "wigmoreTrackSkip";
const newId = () => (globalThis.crypto?.randomUUID?.() ?? `c${Date.now()}${Math.random().toString(16).slice(2)}`).slice(0, 12);
const changeAttrs = { id: { default: null }, author: { default: "" }, authorId: { default: "" }, at: { default: "" } };
const dataAttrs = (a: any, kind: string) => ({ "data-change": kind, "data-change-id": a.id, "data-author": a.author, "data-at": a.at, title: `${kind === "insertion" ? "Inserted" : "Deleted"} by ${a.author}` });

export const Insertion = Mark.create({
  name: "insertion", inclusive: false, excludes: "deletion",
  addAttributes() { return Object.fromEntries(Object.entries(changeAttrs).map(([k, v]) => [k, { ...v, parseHTML: (el: HTMLElement) => el.getAttribute(k === "id" ? "data-change-id" : `data-${k === "authorId" ? "author-id" : k}`), renderHTML: () => ({}) }])); },
  parseHTML() { return [{ tag: "ins[data-change]", priority: 100 }]; },
  renderHTML({ mark, HTMLAttributes }) { return ["ins", mergeAttributes(HTMLAttributes, dataAttrs(mark.attrs, "insertion"), { class: "tc-ins" }), 0]; },
});
export const Deletion = Mark.create({
  name: "deletion", inclusive: false, excludes: "insertion",
  addAttributes() { return Object.fromEntries(Object.entries(changeAttrs).map(([k, v]) => [k, { ...v, parseHTML: (el: HTMLElement) => el.getAttribute(k === "id" ? "data-change-id" : `data-${k === "authorId" ? "author-id" : k}`), renderHTML: () => ({}) }])); },
  parseHTML() { return [{ tag: "del[data-change]", priority: 100 }]; },
  renderHTML({ mark, HTMLAttributes }) { return ["del", mergeAttributes(HTMLAttributes, dataAttrs(mark.attrs, "deletion"), { class: "tc-del" }), 0]; },
});
export const CommentAnchor = Mark.create({
  name: "commentAnchor", inclusive: false, excludes: "",
  addAttributes() { return { id: { default: null, parseHTML: el => el.getAttribute("data-comment-id"), renderHTML: a => ({ "data-comment-id": a.id }) }, resolved: { default: false, parseHTML: el => el.getAttribute("data-resolved") === "true", renderHTML: a => ({ "data-resolved": String(!!a.resolved) }) } }; },
  parseHTML() { return [{ tag: "span[data-comment-id]" }]; },
  renderHTML({ HTMLAttributes }) { return ["span", mergeAttributes(HTMLAttributes, { class: "cm-anchor" }), 0]; },
});

function isRemote(tr: any) { const m = tr.meta || {}; return Object.keys(m).some(k => k.startsWith("y-sync") && m[k]?.isChangeOrigin) || tr.getMeta("addToHistory") === false && Object.keys(m).some(k => k.startsWith("y-")); }

/** Collects the pending changes in document order, grouped by change id. */
export function listChanges(doc: PMNode): Change[] {
  const out = new Map<string, Change>();
  doc.descendants((n, pos) => {
    if (!n.isText) return true;
    for (const m of n.marks) if (m.type.name === "insertion" || m.type.name === "deletion") {
      const c = out.get(m.attrs.id);
      if (c) { c.text += n.text; c.to = pos + n.nodeSize; }
      else out.set(m.attrs.id, { id: m.attrs.id, type: m.type.name as any, author: m.attrs.author, authorId: m.attrs.authorId, at: m.attrs.at, text: n.text || "", from: pos, to: pos + n.nodeSize });
    }
    return false;
  });
  return [...out.values()];
}

function ranges(doc: PMNode, id: string, type?: string) {
  const r: { from: number; to: number; type: string }[] = [];
  doc.descendants((n, pos) => { if (n.isText) for (const m of n.marks) if ((m.type.name === "insertion" || m.type.name === "deletion") && m.attrs.id === id && (!type || m.type.name === type)) r.push({ from: pos, to: pos + n.nodeSize, type: m.type.name }); return true; });
  return r;
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    trackChanges: {
      setSuggesting: (on: boolean) => ReturnType;
      acceptChange: (id: string) => ReturnType; rejectChange: (id: string) => ReturnType;
      acceptAll: () => ReturnType; rejectAll: () => ReturnType;
      addCommentAnchor: (id: string) => ReturnType; removeCommentAnchor: (id: string) => ReturnType;
    };
  }
}

export const TrackChanges = Extension.create<{ user: TrackUser }, { enabled: boolean; user: TrackUser }>({
  name: "trackChanges",
  addOptions() { return { user: { id: "", name: "Someone" } }; },
  addStorage() { return { enabled: false, user: this.options.user }; },
  addExtensions() { return [Insertion, Deletion, CommentAnchor]; },
  addCommands() {
    const resolve = (id: string | null, accept: boolean) => ({ tr, state, dispatch }: any) => {
      const changes = id ? [id] : listChanges(state.doc).map(c => c.id);
      const all = changes.flatMap(cid => ranges(state.doc, cid)).sort((a, b) => b.from - a.from);
      if (!all.length) return false;
      if (dispatch) {
        for (const r of all) {
          const remove = (r.type === "deletion") === accept; // accept deletion / reject insertion → text goes
          if (remove) tr.delete(r.from, r.to); else tr.removeMark(r.from, r.to, state.schema.marks[r.type]);
        }
        tr.setMeta(SKIP, true); dispatch(tr);
      }
      return true;
    };
    return {
      setSuggesting: (on: boolean) => () => { this.storage.enabled = on; return true; },
      acceptChange: (id: string) => resolve(id, true), rejectChange: (id: string) => resolve(id, false),
      acceptAll: () => resolve(null, true), rejectAll: () => resolve(null, false),
      addCommentAnchor: (id: string) => ({ tr, state, dispatch }: any) => { const { from, to } = state.selection; if (from === to) return false; if (dispatch) { tr.addMark(from, to, state.schema.marks.commentAnchor.create({ id })); tr.setMeta(SKIP, true); dispatch(tr); } return true; },
      removeCommentAnchor: (id: string) => ({ tr, state, dispatch }: any) => { let hit = false; state.doc.descendants((n: any, pos: number) => { if (n.isText && n.marks.some((m: any) => m.type.name === "commentAnchor" && m.attrs.id === id)) { hit = true; tr.removeMark(pos, pos + n.nodeSize, state.schema.marks.commentAnchor); } return true; }); if (hit && dispatch) { tr.setMeta(SKIP, true); dispatch(tr); } return hit; },
    };
  },
  addProseMirrorPlugins() {
    const ext = this;
    return [new Plugin({
      key: new PluginKey("wigmoreTrackChanges"),
      appendTransaction(trs, oldState, newState) {
        if (!ext.storage.enabled) return null;
        const src = trs.filter(t => t.docChanged && !t.getMeta(SKIP) && !isRemote(t));
        if (!src.length || src.length !== trs.filter(t => t.docChanged).length) return null;
        const { schema } = newState; const ins = schema.marks.insertion, del = schema.marks.deletion;
        const user = ext.storage.user; const at = new Date().toISOString();
        const tr = newState.tr; let touched = false; let cursor: number | null = null;
        // combined mapping from each step's output doc to newState.doc
        const all: { t: any; i: number }[] = [];
        for (const t of src) t.steps.forEach((_: any, i: number) => all.push({ t, i }));
        for (const { t, i } of all) {
          const step = t.steps[i]; if (!(step instanceof ReplaceStep)) continue;
          const { from, to, slice } = step as any; const before: PMNode = t.docs[i];
          if (from === 0 && to === before.content.size) continue; // whole-document replace (setContent/restore) is not a suggestion
          const after = t.mapping.slice(i + 1); // later steps of the same transaction
          const later = src.slice(src.indexOf(t) + 1).reduce((m: any[], x: any) => m.concat([x.mapping]), []);
          const map = (p: number, assoc = 1) => { let q = after.map(p, assoc); for (const m of later) q = m.map(q, assoc); return tr.mapping.map(q, assoc); };
          // 1. mark inserted text
          if (slice.size > 0) {
            const a = map(from, -1), b = map(from + slice.size, 1);
            const prev = tr.doc.resolve(a).nodeBefore?.marks.find(m => m.type === ins && m.attrs.authorId === user.id);
            tr.removeMark(a, b, del); tr.addMark(a, b, prev ? ins.create(prev.attrs) : ins.create({ id: newId(), author: user.name, authorId: user.id, at })); touched = true;
          }
          // 2. put deleted inline text back as a deletion (own pending insertions really go)
          if (to > from) {
            const $a = before.resolve(from), $b = before.resolve(to);
            if ($a.parent !== $b.parent || !$a.parent.isTextblock) continue; // cross-block deletes are applied as-is
            const nodes: PMNode[] = []; const delId = newId();
            const backspace = oldState.selection.empty && oldState.selection.from === to;
            before.nodesBetween(from, to, (n, pos) => {
              if (!n.isText) return true;
              const s = Math.max(from, pos), e = Math.min(to, pos + n.nodeSize);
              const piece = n.cut(s - pos, e - pos);
              if (piece.marks.some(m => m.type === ins && m.attrs.authorId === user.id)) return false; // deleting your own suggestion removes it
              if (del.isInSet(piece.marks)) { nodes.push(piece); return false; } // already suggested for deletion: keep as is
              nodes.push(piece.mark(del.create({ id: delId, author: user.name, authorId: user.id, at }).addToSet(piece.marks.filter(m => m.type !== ins))));
              return false;
            });
            if (!nodes.length) continue;
            const at0 = map(from, -1);
            // consecutive deletions by the same author (e.g. repeated Backspace) form one change
            const $p = tr.doc.resolve(at0);
            const near = [$p.nodeAfter, $p.nodeBefore].flatMap(n => n ? n.marks : []).find(m => m.type === del && m.attrs.authorId === user.id);
            const frag = Fragment.from(near ? nodes.map(n => n.mark(n.marks.map(m => m.type === del && m.attrs.id === delId ? del.create(near.attrs) : m))) : nodes);
            tr.insert(at0, frag); touched = true;
            if (slice.size === 0) cursor = backspace ? at0 : at0 + frag.size;
          }
        }
        if (!touched) return null;
        if (cursor !== null) tr.setSelection(TextSelection.create(tr.doc, Math.min(cursor, tr.doc.content.size)));
        tr.setMeta(SKIP, true).setMeta("addToHistory", true);
        return tr;
      },
    })];
  },
});
