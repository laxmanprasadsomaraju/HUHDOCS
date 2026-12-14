// Phase 4 pagination spike (feature-flagged). Visual pagination for the single ProseMirror
// document using decorations only: the document model, Yjs collaboration, track changes,
// comments (marks), undo/redo and versions are untouched because nothing is inserted into the
// document. After each layout change the plugin measures top-level blocks and inserts a "page
// gap" widget before the first block that would cross the bottom margin, so content flows onto
// the next page. Manual page breaks (pageBreak nodes) end the page early.
//
// Known limits of the spike (see docs/PHASE4_EDITOR_FIDELITY_REPORT.md):
//  * a single block taller than a page (very long table, huge image) cannot be split on screen;
//    it is moved to a new page and overflows that page. PDF export (Chromium print via
//    Gotenberg) does split tables across pages and repeats header rows, so the PDF is correct.
//  * line-level splitting of a long paragraph is not done on screen (the paragraph moves whole).
//  * measurement uses the browser's layout, so the on-screen page break can differ from the
//    PDF by a line when fonts differ; the golden-document comparison measures this.
import { Extension } from "@tiptap/core";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";

export type PaginationOptions = {
  pageHeight: number;      // px, full sheet height (A4 1123 at 96 dpi)
  margin: number;          // px, top and bottom margin inside the sheet
  gap: number;             // px, visible gap between sheets
  headerText?: string;
  footerText?: string;     // supports {page} and {pages}
  pageNumbers?: boolean;
  onPages?: (pages: number) => void;
};

export const paginationKey = new PluginKey<{ deco: DecorationSet; breaks: Break[] }>("pagination");
type Break = { pos: number; height: number; page: number };

function footer(o: PaginationOptions, page: number, pages: number) {
  if (o.footerText) return o.footerText.replace("{page}", String(page)).replace("{pages}", String(pages));
  return o.pageNumbers === false ? "" : `Page ${page} of ${pages}`;
}

function gapWidget(o: PaginationOptions, b: Break, pages: number) {
  return () => {
    const el = document.createElement("div");
    el.className = "pg-gap"; el.contentEditable = "false"; el.setAttribute("aria-hidden", "true");
    el.style.height = `${b.height}px`;
    el.dataset.page = String(b.page);
    const f = document.createElement("div"); f.className = "pg-footer"; f.textContent = footer(o, b.page, pages);
    const band = document.createElement("div"); band.className = "pg-band"; band.style.height = `${o.gap}px`;
    const h = document.createElement("div"); h.className = "pg-header"; h.textContent = o.headerText || "";
    // the remaining space of the current page, the bottom margin, the band and the next top margin
    el.append(f, band, h);
    f.style.bottom = `${o.gap + o.margin}px`; band.style.bottom = `${o.margin}px`; h.style.bottom = `${Math.max(0, o.margin - 28)}px`;
    return el;
  };
}

/** Pure layout: given block offsets/heights in an un-paginated flow, compute break positions. */
export function computeBreaks(blocks: { pos: number; top: number; height: number; forceBreakAfter?: boolean }[], o: PaginationOptions): Break[] {
  const content = o.pageHeight - 2 * o.margin;
  const out: Break[] = [];
  let pageStart = blocks.length ? blocks[0].top : 0; // natural y where the current page's content starts
  let shift = 0; let page = 1;
  for (let i = 0; i < blocks.length; i++) {
    const b = blocks[i];
    const top = b.top - pageStart; const bottom = top + b.height;
    if (bottom > content && top > 0) {
      const remaining = content - top;
      out.push({ pos: b.pos, height: Math.max(0, remaining) + 2 * o.margin + o.gap, page });
      page++; pageStart = b.top; shift += remaining;
    }
    if (b.forceBreakAfter && i + 1 < blocks.length) {
      const next = blocks[i + 1]; const used = (b.top + b.height) - pageStart; const remaining = Math.max(0, content - used);
      out.push({ pos: next.pos, height: remaining + 2 * o.margin + o.gap, page });
      page++; pageStart = next.top;
    }
  }
  void shift;
  return out;
}

function measure(view: EditorView, current: Break[]) {
  const root = view.dom as HTMLElement; const rootTop = root.getBoundingClientRect().top;
  const zoom = (root.offsetHeight && root.getBoundingClientRect().height) ? root.getBoundingClientRect().height / root.offsetHeight : 1;
  const gapBefore = new Map(current.map(b => [b.pos, b.height]));
  const blocks: { pos: number; top: number; height: number; forceBreakAfter?: boolean }[] = [];
  let removed = 0;
  view.state.doc.forEach((node, offset) => {
    const dom = view.nodeDOM(offset) as HTMLElement | null;
    if (!dom || !(dom instanceof HTMLElement)) return;
    removed += gapBefore.get(offset) || 0;
    const r = dom.getBoundingClientRect();
    const cs = getComputedStyle(dom);
    const mt = parseFloat(cs.marginTop) || 0; const mb = parseFloat(cs.marginBottom) || 0;
    blocks.push({ pos: offset, top: (r.top - rootTop) / zoom - removed - mt, height: r.height / zoom + mt + mb, forceBreakAfter: node.type.name === "pageBreak" });
  });
  return blocks;
}

export const Pagination = Extension.create<PaginationOptions>({
  name: "pagination",
  addOptions() { return { pageHeight: 1123, margin: 76, gap: 24, pageNumbers: true }; },
  addProseMirrorPlugins() {
    const o = this.options;
    let raf = 0; let lastSig = "";
    return [new Plugin({
      key: paginationKey,
      state: {
        init: () => ({ deco: DecorationSet.empty, breaks: [] as Break[] }),
        apply(tr, prev) {
          const meta = tr.getMeta(paginationKey) as { breaks: Break[] } | undefined;
          if (meta) {
            const pages = meta.breaks.length + 1;
            const decos = meta.breaks.map(b => Decoration.widget(b.pos, gapWidget(o, b, pages), { side: -1, key: `pg-${b.page}-${b.height}-${pages}`, ignoreSelection: true }));
            return { deco: DecorationSet.create(tr.doc, decos), breaks: meta.breaks };
          }
          return { deco: prev.deco.map(tr.mapping, tr.doc), breaks: prev.breaks.map(b => ({ ...b, pos: tr.mapping.map(b.pos) })) };
        },
      },
      props: { decorations(state) { return paginationKey.getState(state)?.deco; } },
      view(view) {
        const run = () => {
          raf = 0;
          const cur = paginationKey.getState(view.state)?.breaks || [];
          const breaks = computeBreaks(measure(view, cur), o);
          const sig = breaks.map(b => `${b.pos}:${Math.round(b.height)}`).join("|");
          o.onPages?.(breaks.length + 1);
          if (sig === lastSig) return;
          lastSig = sig;
          view.dispatch(view.state.tr.setMeta(paginationKey, { breaks }).setMeta("addToHistory", false));
        };
        const schedule = () => { if (!raf) raf = requestAnimationFrame(run); };
        const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
        ro?.observe(view.dom);
        schedule();
        return { update: (_v, prevState) => { if (!prevState.doc.eq(view.state.doc)) schedule(); }, destroy: () => { ro?.disconnect(); if (raf) cancelAnimationFrame(raf); } };
      },
    })];
  },
});
