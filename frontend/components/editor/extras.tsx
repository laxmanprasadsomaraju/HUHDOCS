"use client";
// The rest of the open-source (MIT) Tiptap 3 feature set wired into the document editor:
// @mentions of teammates, :emoji: shortcodes, KaTeX maths (inline and block), collapsible
// details, a live table of contents, stable block ids, invisible characters, syntax-highlighted
// code blocks and YouTube embeds. No Tiptap Pro / commercial packages are used.
import React, { forwardRef, useEffect, useImperativeHandle, useState } from "react";
import { ReactRenderer } from "@tiptap/react";
import { computePosition, flip, shift, offset } from "@floating-ui/dom";
import Mention from "@tiptap/extension-mention";
import { emojis } from "@tiptap/extension-emoji";
import { Extension, Node } from "@tiptap/core";
import Suggestion from "@tiptap/suggestion";
import { PluginKey } from "@tiptap/pm/state";
import { NodeViewWrapper, ReactNodeViewRenderer } from "@tiptap/react";
import { Mathematics } from "@tiptap/extension-mathematics";
import { Details, DetailsSummary, DetailsContent } from "@tiptap/extension-details";
import { TableOfContents, getHierarchicalIndexes } from "@tiptap/extension-table-of-contents";
import UniqueID from "@tiptap/extension-unique-id";
import InvisibleCharacters from "@tiptap/extension-invisible-characters";
import CodeBlockLowlight from "@tiptap/extension-code-block-lowlight";
import Youtube from "@tiptap/extension-youtube";
import Audio from "@tiptap/extension-audio";
import Twitch from "@tiptap/extension-twitch";
import { RubyText } from "@tiptap/extension-ruby-text";
import { Markdown } from "@tiptap/markdown";
import { createLowlight, common } from "lowlight";
import { api } from "@/lib/api";
import "katex/dist/katex.min.css";

type PickItem = { key: string; label: string; hint?: string; raw: any };

const PickList = forwardRef<any, { items: PickItem[]; command: (raw: any) => void; empty: string; title: string }>(function PickList({ items, command, empty, title }, ref) {
  const [sel, setSel] = useState(0);
  useEffect(() => setSel(0), [items]);
  useImperativeHandle(ref, () => ({ onKeyDown: ({ event }: any) => {
    if (event.key === "ArrowDown") { setSel(s => (s + 1) % Math.max(items.length, 1)); return true; }
    if (event.key === "ArrowUp") { setSel(s => (s - 1 + items.length) % Math.max(items.length, 1)); return true; }
    if (event.key === "Enter" || event.key === "Tab") { if (items[sel]) command(items[sel].raw); return true; }
    return false; } }));
  if (!items.length) return <div className="slash-menu" role="listbox" aria-label={title}><div className="slash-empty">{empty}</div></div>;
  return <div className="slash-menu" role="listbox" aria-label={title}>{items.map((it, i) =>
    <button key={it.key} type="button" role="option" aria-selected={i === sel} className={`slash-item ${i === sel ? "on" : ""}`} onMouseEnter={() => setSel(i)} onMouseDown={e => { e.preventDefault(); command(it.raw); }}>
      <span>{it.label}</span>{it.hint && <span className="faint small">{it.hint}</span>}</button>)}</div>;
});

/** Floating suggestion list shared by mentions and emoji. */
function pickRender(map: (raw: any) => PickItem, empty: string, title: string) {
  return () => {
    let r: ReactRenderer<any> | null = null; let el: HTMLElement | null = null;
    const props2 = (p: any) => ({ items: (p.items || []).map(map), command: (raw: any) => p.command(raw), empty, title });
    const place = (clientRect?: (() => DOMRect | null) | null) => { if (!el || !clientRect) return; const rect = clientRect(); if (!rect) return;
      computePosition({ getBoundingClientRect: () => rect } as any, el, { placement: "bottom-start", middleware: [offset(6), flip(), shift({ padding: 8 })] }).then(({ x, y }) => { if (el) Object.assign(el.style, { left: `${x}px`, top: `${y}px` }); }); };
    return {
      onStart: (p: any) => { r = new ReactRenderer(PickList, { props: props2(p), editor: p.editor }); el = document.createElement("div"); el.style.position = "fixed"; el.style.zIndex = "60"; el.appendChild(r.element); document.body.appendChild(el); place(p.clientRect); },
      onUpdate: (p: any) => { r?.updateProps(props2(p)); place(p.clientRect); },
      onKeyDown: (p: any) => { if (p.event.key === "Escape") { el?.remove(); el = null; return true; } return r?.ref?.onKeyDown(p) ?? false; },
      onExit: () => { el?.remove(); r?.destroy(); el = null; r = null; },
    };
  };
}

let membersCache: Promise<any[]> | null = null;
const members = () => (membersCache ??= api<any[]>("/members").catch(() => []));

// ":smile" → picks an emoji and inserts the character itself (plain text, so it survives PDF,
// DOCX export and search unchanged). Emoji data from @tiptap/extension-emoji (MIT).
const EmojiShortcodes = Extension.create({
  name: "emojiShortcodes",
  addProseMirrorPlugins() {
    return [Suggestion({
      editor: this.editor, char: ":", pluginKey: new PluginKey("emojiShortcodes"), allowSpaces: false,
      items: ({ query }: { query: string }) => query.length < 1 ? [] : emojis.filter(e => e.emoji && (e.shortcodes.some(s => s.startsWith(query.toLowerCase())) || e.tags.some(t => t.startsWith(query.toLowerCase())))).slice(0, 8),
      command: ({ editor, range, props }: any) => { editor.chain().focus().deleteRange(range).insertContent(props.emoji).run(); },
      render: pickRender(e => ({ key: e.name, label: `${e.emoji} ${e.name.replace(/_/g, " ")}`, hint: `:${e.shortcodes[0]}:`, raw: { emoji: e.emoji } }), "No emoji", "Insert emoji"),
    })];
  },
});

// Live table of contents block (reads the TableOfContents extension's storage; click to jump).
function TocView({ editor }: any) {
  const [items, setItems] = useState<any[]>(() => editor.storage.tableOfContents?.content || []);
  useEffect(() => { const f = () => setItems([...(editor.storage.tableOfContents?.content || [])]); editor.on("update", f); f(); return () => { editor.off("update", f); }; }, [editor]);
  return <NodeViewWrapper><nav className="toc-block" contentEditable={false} data-drag-handle aria-label="Table of contents"><div className="k">Contents</div>
    {items.length === 0 && <div className="faint small">Add headings and they appear here.</div>}
    {items.map((it: any) => <button type="button" key={it.id} className="toc-link" style={{ paddingLeft: (it.level - 1) * 14 }} onClick={() => editor.chain().focus().setTextSelection(it.pos + 1).scrollIntoView().run()}>
      {it.textContent}</button>)}</nav></NodeViewWrapper>;
}
export const TocBlock = Node.create({ name: "tableOfContentsBlock", group: "block", atom: true, draggable: true, selectable: true,
  parseHTML: () => [{ tag: "nav[data-toc]" }], renderHTML: () => ["nav", { "data-toc": "" }, "Contents"],
  addNodeView() { return ReactNodeViewRenderer(TocView as any); } });

export type TocItem = { id: string; level: number; text: string; itemIndex: string; isActive: boolean; pos: number };

const lowlight = createLowlight(common);

export function extraExtensions(opts: { onToc?: (items: TocItem[]) => void; collab?: boolean }) {
  return [
    Mention.configure({
      HTMLAttributes: { class: "mention" },
      renderText: ({ node }) => `@${node.attrs.label ?? node.attrs.id}`,
      suggestion: {
        char: "@",
        items: async ({ query }: { query: string }) => (await members()).filter(m => `${m.name} ${m.email}`.toLowerCase().includes(query.toLowerCase())).slice(0, 8),
        render: pickRender(m => ({ key: m.id, label: m.name || m.email, hint: m.role, raw: { id: m.id, label: m.name || m.email } }), "No teammate matches", "Mention a teammate"),
      } as any,
    }),
    EmojiShortcodes,
    Mathematics.configure({ katexOptions: { throwOnError: false } }),
    Details.configure({ persist: true, HTMLAttributes: { class: "details" } }), DetailsSummary, DetailsContent,
    TocBlock,
    TableOfContents.configure({ getIndex: getHierarchicalIndexes, onUpdate: (items: any[]) => opts.onToc?.(items as TocItem[]) }),
    // stable ids on headings/paragraphs: used for deep links, anchors and the table of contents.
    // Not applied under collaboration, where ids would be created concurrently by each client.
    ...(opts.collab ? [] : [UniqueID.configure({ types: ["heading", "paragraph"] })]),
    InvisibleCharacters.configure({ visible: false }),
    CodeBlockLowlight.configure({ lowlight, defaultLanguage: "plaintext" }),
    Youtube.configure({ nocookie: true, controls: true, width: 640, height: 360 }),
    Twitch.configure({ width: 640, height: 360, allowFullscreen: true }),
    Audio.configure({ controls: true, HTMLAttributes: { class: "audio-embed" } }),
    // ruby annotations (pronunciation guides above characters, e.g. names in Japanese contracts)
    RubyText,
    // Markdown in and out: paste/import .md, export .md (all MIT, Tiptap open source)
    Markdown,
  ];
}

/** Insertable blocks for the slash menu and the Blocks rail. */
export const EXTRA_BLOCKS: { key: string; label: string; group: string; content: any }[] = [
  { key: "toc", label: "Table of contents", group: "Layout", content: { type: "tableOfContentsBlock" } },
  { key: "details", label: "Collapsible section", group: "Layout", content: { type: "details", content: [{ type: "detailsSummary", content: [{ type: "text", text: "Click to expand" }] }, { type: "detailsContent", content: [{ type: "paragraph", content: [{ type: "text", text: "Hidden detail, e.g. technical specification or FAQ answer." }] }] }] } },
  { key: "math", label: "Formula (block)", group: "Text", content: { type: "blockMath", attrs: { latex: "\\text{Total} = \\sum_{i=1}^{n} q_i \\times p_i" } } },
  { key: "code", label: "Code block", group: "Text", content: { type: "codeBlock", attrs: { language: "json" }, content: [{ type: "text", text: "{\n  \"quote\": \"Q-2026-00042\"\n}" }] } },
];
