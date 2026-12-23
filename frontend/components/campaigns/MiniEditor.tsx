"use client";
// Compact Tiptap editor for email text blocks. Only marks the email renderer supports are
// offered: bold, italic, underline, strike, links, lists, quote, alignment and merge tags.
import { useEffect } from "react";
import { EditorContent, useEditor, useEditorState } from "@tiptap/react";
import StarterKit from "@tiptap/starter-kit";
import TextAlign from "@tiptap/extension-text-align";
import { Bold, Italic, Underline, Strikethrough, Link2, List, ListOrdered, Quote, AlignLeft, AlignCenter, AlignRight, Braces } from "lucide-react";
import { MERGE_TAGS } from "@/lib/email-blocks";

export function MiniEditor({ value, onChange, testId }: { value: any; onChange: (json: any) => void; testId?: string }) {
  const editor = useEditor({
    immediatelyRender: false,
    extensions: [
      StarterKit.configure({ heading: { levels: [2, 3] }, codeBlock: false, code: false, horizontalRule: false, link: { openOnClick: false, autolink: true, defaultProtocol: "https" } }),
      TextAlign.configure({ types: ["paragraph", "heading"] }),
    ],
    content: value || { type: "doc", content: [{ type: "paragraph" }] },
    onUpdate: ({ editor }) => onChange(editor.getJSON()),
    editorProps: { attributes: { class: "mini-editor-body", "data-testid": testId || "mini-editor" } },
  });
  // replace content when a different block is selected
  useEffect(() => { if (editor && value && JSON.stringify(editor.getJSON()) !== JSON.stringify(value)) editor.commands.setContent(value, { emitUpdate: false }); }, [value, editor]);
  const st = useEditorState({ editor, selector: ({ editor: e }) => e ? ({ b: e.isActive("bold"), i: e.isActive("italic"), u: e.isActive("underline"), s: e.isActive("strike"), a: e.isActive("link"), ul: e.isActive("bulletList"), ol: e.isActive("orderedList"), q: e.isActive("blockquote"), c: e.isActive({ textAlign: "center" }), r: e.isActive({ textAlign: "right" }) }) : null });
  if (!editor) return <div className="mini-editor skeleton" style={{ height: 90 }} />;
  const btn = (on: boolean | undefined, label: string, icon: React.ReactNode, run: () => void) =>
    <button type="button" className={`btn xs ghost icon${on ? " on" : ""}`} aria-label={label} aria-pressed={!!on} title={label} onMouseDown={e => e.preventDefault()} onClick={run}>{icon}</button>;
  const link = () => {
    const prev = editor.getAttributes("link").href || "https://";
    const url = window.prompt("Link address (https://… or mailto:…)", prev);
    if (url === null) return;
    if (!url || url === "https://") editor.chain().focus().unsetLink().run();
    else if (/^(https?:\/\/|mailto:)/i.test(url)) editor.chain().focus().extendMarkRange("link").setLink({ href: url }).run();
    else window.alert("Links must start with https://, http:// or mailto:");
  };
  return <div className="mini-editor">
    <div className="mini-editor-bar" role="toolbar" aria-label="Text formatting">
      {btn(st?.b, "Bold", <Bold size={14} />, () => editor.chain().focus().toggleBold().run())}
      {btn(st?.i, "Italic", <Italic size={14} />, () => editor.chain().focus().toggleItalic().run())}
      {btn(st?.u, "Underline", <Underline size={14} />, () => editor.chain().focus().toggleUnderline().run())}
      {btn(st?.s, "Strikethrough", <Strikethrough size={14} />, () => editor.chain().focus().toggleStrike().run())}
      {btn(st?.a, "Link", <Link2 size={14} />, link)}
      <span className="sep" />
      {btn(st?.ul, "Bullet list", <List size={14} />, () => editor.chain().focus().toggleBulletList().run())}
      {btn(st?.ol, "Numbered list", <ListOrdered size={14} />, () => editor.chain().focus().toggleOrderedList().run())}
      {btn(st?.q, "Quote", <Quote size={14} />, () => editor.chain().focus().toggleBlockquote().run())}
      <span className="sep" />
      {btn(!st?.c && !st?.r, "Align left", <AlignLeft size={14} />, () => editor.chain().focus().setTextAlign("left").run())}
      {btn(st?.c, "Align centre", <AlignCenter size={14} />, () => editor.chain().focus().setTextAlign("center").run())}
      {btn(st?.r, "Align right", <AlignRight size={14} />, () => editor.chain().focus().setTextAlign("right").run())}
      <span className="sep" />
      <label className="row" style={{ gap: 4 }} title="Insert a merge tag"><Braces size={14} aria-hidden />
        <select className="select xs" aria-label="Insert merge tag" value="" onChange={e => { if (e.target.value) editor.chain().focus().insertContent(`{{${e.target.value}}}`).run(); }}>
          <option value="">Merge tag</option>{MERGE_TAGS.map(t => <option key={t} value={t}>{t.replace(/_/g, " ")}</option>)}
        </select></label>
    </div>
    <EditorContent editor={editor} />
  </div>;
}
