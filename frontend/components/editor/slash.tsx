"use client";
// Slash command menu ("/" at the start of an empty line or after a space), built on the
// MIT @tiptap/suggestion utility. Keyboard: ↑ ↓ Enter, Esc closes.
import React, { forwardRef, useEffect, useImperativeHandle, useState } from "react";
import { Extension } from "@tiptap/core";
import Suggestion from "@tiptap/suggestion";
import { ReactRenderer } from "@tiptap/react";
import { computePosition, flip, shift, offset } from "@floating-ui/dom";

export type SlashItem = { key: string; label: string; group: string; hint?: string; run: (editor: any) => void };

const SlashList = forwardRef<any, { items: SlashItem[]; command: (i: SlashItem) => void }>(function SlashList({ items, command }, ref) {
  const [sel, setSel] = useState(0);
  useEffect(() => setSel(0), [items]);
  useImperativeHandle(ref, () => ({ onKeyDown: ({ event }: any) => {
    if (event.key === "ArrowDown") { setSel(s => (s + 1) % Math.max(items.length, 1)); return true; }
    if (event.key === "ArrowUp") { setSel(s => (s - 1 + items.length) % Math.max(items.length, 1)); return true; }
    if (event.key === "Enter") { if (items[sel]) command(items[sel]); return true; }
    return false; } }));
  if (!items.length) return <div className="slash-menu" role="listbox"><div className="slash-empty">No matching blocks</div></div>;
  let last = "";
  return <div className="slash-menu" role="listbox" aria-label="Insert block">{items.map((it, i) => { const head = it.group !== last ? (last = it.group, <div key={"g" + it.group} className="slash-group">{it.group}</div>) : null;
    return <React.Fragment key={it.key}>{head}<button type="button" role="option" aria-selected={i === sel} className={`slash-item ${i === sel ? "on" : ""}`} onMouseEnter={() => setSel(i)} onMouseDown={e => { e.preventDefault(); command(it); }}><span>{it.label}</span>{it.hint && <span className="faint tiny">{it.hint}</span>}</button></React.Fragment>; })}</div>;
});

export function slashExtension(getItems: () => SlashItem[]) {
  return Extension.create({
    name: "slashCommand",
    addProseMirrorPlugins() {
      return [Suggestion({
        editor: this.editor, char: "/", allowSpaces: false, startOfLine: false,
        items: ({ query }) => { const q = query.toLowerCase(); return getItems().filter(i => !q || i.label.toLowerCase().includes(q) || i.key.includes(q) || i.group.toLowerCase().includes(q)).slice(0, 30); },
        command: ({ editor, range, props }: any) => { editor.chain().focus().deleteRange(range).run(); (props as SlashItem).run(editor); },
        render: () => {
          let r: ReactRenderer<any> | null = null; let el: HTMLElement | null = null;
          const place = (clientRect?: (() => DOMRect | null) | null) => { if (!el || !clientRect) return; const rect = clientRect(); if (!rect) return;
            computePosition({ getBoundingClientRect: () => rect } as any, el, { placement: "bottom-start", middleware: [offset(6), flip(), shift({ padding: 8 })] }).then(({ x, y }) => { if (el) Object.assign(el.style, { left: `${x}px`, top: `${y}px` }); }); };
          return {
            onStart: (props: any) => { r = new ReactRenderer(SlashList, { props, editor: props.editor }); el = document.createElement("div"); el.style.position = "fixed"; el.style.zIndex = "50"; el.appendChild(r.element); document.body.appendChild(el); place(props.clientRect); },
            onUpdate: (props: any) => { r?.updateProps(props); place(props.clientRect); },
            onKeyDown: (props: any) => { if (props.event.key === "Escape") { el?.remove(); el = null; return true; } return r?.ref?.onKeyDown(props) ?? false; },
            onExit: () => { el?.remove(); r?.destroy(); el = null; r = null; },
          };
        },
      })];
    },
  });
}
