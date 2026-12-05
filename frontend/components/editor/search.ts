// Search & replace for Tiptap (no paid dependency). Highlights matches with decorations,
// supports case sensitivity, next/previous, replace and replace-all as one undo step.
import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";

export type Match = { from: number; to: number };
export const searchKey = new PluginKey("wigmoreSearch");

export function findMatches(doc: PMNode, term: string, caseSensitive = false): Match[] {
  if (!term) return [];
  const out: Match[] = []; const needle = caseSensitive ? term : term.toLowerCase();
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    // Build the block's text with a position map (inline atoms count as one char).
    let text = ""; const map: number[] = [];
    node.forEach((child, offset) => {
      if (child.isText) { for (let i = 0; i < child.text!.length; i++) { text += child.text![i]; map.push(pos + 1 + offset + i); } }
      else { text += "\ufffc"; map.push(pos + 1 + offset); }
    });
    const hay = caseSensitive ? text : text.toLowerCase();
    let i = hay.indexOf(needle);
    while (i !== -1) { out.push({ from: map[i], to: map[i + needle.length - 1] + 1 }); i = hay.indexOf(needle, i + Math.max(needle.length, 1)); }
    return false;
  });
  return out;
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    search: {
      setSearch: (term: string, caseSensitive?: boolean) => ReturnType;
      searchNext: () => ReturnType;
      searchPrev: () => ReturnType;
      replaceCurrent: (replacement: string) => ReturnType;
      replaceAll: (replacement: string) => ReturnType;
    };
  }
}

export const SearchReplace = Extension.create({
  name: "searchReplace",
  addStorage() { return { term: "", caseSensitive: false, index: 0, matches: [] as Match[] }; },
  addCommands() {
    const st = () => this.storage as any;
    const refresh = (tr: any) => tr.setMeta(searchKey, { refresh: true });
    return {
      setSearch: (term, caseSensitive = false) => ({ tr, dispatch }) => { st().term = term; st().caseSensitive = caseSensitive; st().index = 0; if (dispatch) refresh(tr); return true; },
      searchNext: () => ({ tr, dispatch, editor }) => { const m = st().matches; if (!m.length) return false; st().index = (st().index + 1) % m.length; if (dispatch) { refresh(tr); editor.commands.setTextSelection(m[st().index]); } return true; },
      searchPrev: () => ({ tr, dispatch, editor }) => { const m = st().matches; if (!m.length) return false; st().index = (st().index - 1 + m.length) % m.length; if (dispatch) { refresh(tr); editor.commands.setTextSelection(m[st().index]); } return true; },
      replaceCurrent: (replacement) => ({ tr, dispatch, state }) => {
        const m = findMatches(state.doc, st().term, st().caseSensitive); const cur = m[st().index]; if (!cur) return false;
        if (dispatch) { replacement ? tr.insertText(replacement, cur.from, cur.to) : tr.delete(cur.from, cur.to); refresh(tr); } return true; },
      replaceAll: (replacement) => ({ tr, dispatch, state }) => {
        const m = findMatches(state.doc, st().term, st().caseSensitive); if (!m.length) return false;
        if (dispatch) { for (let i = m.length - 1; i >= 0; i--) { replacement ? tr.insertText(replacement, m[i].from, m[i].to) : tr.delete(m[i].from, m[i].to); } st().index = 0; refresh(tr); } return true; },
    };
  },
  addKeyboardShortcuts() { return { "Mod-f": () => { window.dispatchEvent(new CustomEvent("wigmore:find")); return true; } }; },
  addProseMirrorPlugins() {
    const ext = this;
    return [new Plugin({
      key: searchKey,
      state: {
        init: () => DecorationSet.empty,
        apply(tr, old, _o, newState) {
          const s: any = ext.storage;
          if (!tr.docChanged && !tr.getMeta(searchKey)) return old.map(tr.mapping, tr.doc);
          const m = findMatches(newState.doc, s.term, s.caseSensitive); s.matches = m; if (s.index >= m.length) s.index = 0;
          return DecorationSet.create(newState.doc, m.map((x, i) => Decoration.inline(x.from, x.to, { class: i === s.index ? "search-hit current" : "search-hit" })));
        },
      },
      props: { decorations(state) { return this.getState(state); } },
    })];
  },
});
