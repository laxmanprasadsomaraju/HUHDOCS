// DOCX import/export without paid dependencies:
//  * export: `docx` (MIT) builds a real Word document from the editor JSON
//  * import: `mammoth` (BSD-2-Clause) converts .docx to semantic HTML which Tiptap parses;
//    embedded images are uploaded to our own storage instead of staying as data URIs.
// Limits are documented in docs/TIPTAP_FEATURE_AUDIT.md (no tracked changes / comments import).

type J = any;
const PT = 2; // docx half-points per pt

function runsOf(node: J, d: any, vars: Record<string, any>): any[] {
  const out: any[] = [];
  for (const c of node.content || []) {
    if (c.type === "text") {
      const m: Record<string, any> = {}; let link: string | null = null;
      for (const mk of c.marks || []) {
        if (mk.type === "bold") m.bold = true; else if (mk.type === "italic") m.italics = true; else if (mk.type === "underline") m.underline = {}; else if (mk.type === "strike") m.strike = true;
        else if (mk.type === "subscript") m.subScript = true; else if (mk.type === "superscript") m.superScript = true; else if (mk.type === "code") m.font = "Courier New";
        else if (mk.type === "highlight") m.shading = { fill: (mk.attrs?.color || "#fde68a").replace("#", ""), type: d.ShadingType.CLEAR, color: "auto" };
        else if (mk.type === "link") link = mk.attrs?.href || null;
        else if (mk.type === "textStyle") { const a = mk.attrs || {}; if (a.color && /^#[0-9a-f]{6}$/i.test(a.color)) m.color = a.color.slice(1); if (a.fontFamily) m.font = String(a.fontFamily).split(",")[0].replace(/['"]/g, "").trim(); const sz = parseFloat(a.fontSize); if (sz) m.size = Math.round(sz * PT); }
      }
      const text = String(c.text || "").replace(/\{\{\s*([\w.]+)\s*\}\}/g, (_: string, k: string) => vars[k] ?? `[${k}]`);
      const r = new d.TextRun({ text, ...m });
      out.push(link ? new d.ExternalHyperlink({ link, children: [new d.TextRun({ text, ...m, style: "Hyperlink" })] }) : r);
    } else if (c.type === "hardBreak") out.push(new d.TextRun({ break: 1 }));
    else if (c.type === "variable") out.push(new d.TextRun({ text: String(vars[c.attrs?.name] ?? `{{${c.attrs?.name}}}`) }));
    else if (c.content) out.push(...runsOf(c, d, vars));
  }
  return out;
}
const ALIGN: Record<string, string> = { left: "left", center: "center", right: "right", justify: "both" };

async function blocks(nodes: J[], d: any, vars: Record<string, any>, ctx: { list?: string; level?: number; images: Map<string, ArrayBuffer> }): Promise<any[]> {
  const out: any[] = [];
  for (const n of nodes || []) {
    const align = ALIGN[n.attrs?.textAlign] ? { alignment: ALIGN[n.attrs.textAlign] } : {};
    switch (n.type) {
      case "paragraph": out.push(new d.Paragraph({ children: runsOf(n, d, vars), ...align, ...(ctx.list ? { numbering: { reference: ctx.list, level: ctx.level || 0 } } : {}) })); break;
      case "heading": out.push(new d.Paragraph({ children: runsOf(n, d, vars), heading: [d.HeadingLevel.TITLE, d.HeadingLevel.HEADING_1, d.HeadingLevel.HEADING_2, d.HeadingLevel.HEADING_3, d.HeadingLevel.HEADING_4][Math.min(n.attrs?.level || 1, 4)] ?? d.HeadingLevel.HEADING_1, ...align })); break;
      case "bulletList": case "orderedList": case "taskList":
        for (const li of n.content || []) {
          const prefix = n.type === "taskList" ? (li.attrs?.checked ? "☑ " : "☐ ") : "";
          for (const [i, c] of (li.content || []).entries()) {
            if (c.type === "paragraph") out.push(new d.Paragraph({ children: [...(prefix && i === 0 ? [new d.TextRun(prefix)] : []), ...runsOf(c, d, vars)], ...(n.type === "taskList" ? {} : { numbering: { reference: n.type === "orderedList" ? "ol" : "ul", level: ctx.level || 0 } }) }));
            else out.push(...await blocks([c], d, vars, { ...ctx, level: (ctx.level || 0) + 1 }));
          }
        }
        break;
      case "blockquote": for (const c of await blocks(n.content, d, vars, ctx)) out.push(c); break;
      case "horizontalRule": out.push(new d.Paragraph({ border: { bottom: { color: "999999", space: 1, style: d.BorderStyle.SINGLE, size: 6 } } })); break;
      case "pageBreak": case "sectionBreak": out.push(new d.Paragraph({ children: [new d.PageBreak()] })); break;
      case "table": {
        const rows = [];
        for (const [ri, r] of (n.content || []).entries()) {
          const cells = [];
          for (const c of r.content || []) cells.push(new d.TableCell({ children: (await blocks(c.content, d, vars, ctx)).length ? await blocks(c.content, d, vars, ctx) : [new d.Paragraph("")], columnSpan: c.attrs?.colspan > 1 ? c.attrs.colspan : undefined, rowSpan: c.attrs?.rowspan > 1 ? c.attrs.rowspan : undefined, shading: c.attrs?.backgroundColor ? { fill: String(c.attrs.backgroundColor).replace("#", ""), type: d.ShadingType.CLEAR, color: "auto" } : undefined }));
          rows.push(new d.TableRow({ children: cells, tableHeader: ri === 0 && (r.content || []).every((c: J) => c.type === "tableHeader") }));
        }
        out.push(new d.Table({ rows, width: { size: 100, type: d.WidthType.PERCENTAGE } })); break;
      }
      case "pricingTable": {
        const head = ["Item", "Qty", "Unit price", "Amount"]; const rows = [head, ...(n.attrs?.rows || []), ["Total", "", "", n.attrs?.total || ""]];
        out.push(new d.Table({ width: { size: 100, type: d.WidthType.PERCENTAGE }, rows: rows.map((r: string[], i: number) => new d.TableRow({ tableHeader: i === 0, children: r.map(c => new d.TableCell({ children: [new d.Paragraph({ children: [new d.TextRun({ text: String(c), bold: i === 0 || i === rows.length - 1 })] })] })) })) })); break;
      }
      case "image": {
        const buf = ctx.images.get(n.attrs?.src);
        if (buf) { const w = Math.min(n.attrs?.width || 500, 600); out.push(new d.Paragraph({ alignment: ALIGN[n.attrs?.align] || "center", children: [new d.ImageRun({ data: buf, type: /\.jpe?g|jpeg/i.test(n.attrs.src) ? "jpg" : "png", transformation: { width: w, height: Math.round(w * 0.5) } })] })); }
        if (n.attrs?.caption) out.push(new d.Paragraph({ alignment: "center", children: [new d.TextRun({ text: n.attrs.caption, italics: true, size: 18 })] }));
        break;
      }
      case "signatureField": case "initialsField": out.push(new d.Paragraph({ spacing: { before: 480 }, children: [new d.TextRun("______________________________")] }), new d.Paragraph({ children: [new d.TextRun({ text: `${n.attrs?.role || "Signer"}${n.type === "initialsField" ? " (initials)" : ""}`, size: 18 })] })); break;
      case "formField": out.push(new d.Paragraph({ children: [new d.TextRun({ text: `${n.attrs?.label || "Field"}${n.attrs?.required ? " *" : ""}: `, bold: true }), new d.TextRun(n.attrs?.kind === "checkbox" ? "☐" : "____________________")] })); break;
      case "paymentBlock": out.push(new d.Paragraph("Payment is collected online after signing.")); break;
      case "approvalBlock": break; // internal only
      case "conditional": if (String(vars[n.attrs?.variable] ?? "") === String(n.attrs?.equals ?? "")) out.push(...await blocks(n.content, d, vars, ctx)); break;
      case "columns": for (const c of n.content || []) out.push(...await blocks(c.content, d, vars, ctx)); break;
      case "coverPage": out.push(...await blocks(n.content, d, vars, ctx), new d.Paragraph({ children: [new d.PageBreak()] })); break;
      case "video": out.push(new d.Paragraph({ children: [new d.TextRun(`Video: ${n.attrs?.src || ""}`)] })); break;
      default: if (n.content) out.push(...await blocks(n.content, d, vars, ctx));
    }
  }
  return out;
}

function collectImages(n: J, out: Set<string>) { if (n?.type === "image" && n.attrs?.src) out.add(n.attrs.src); for (const c of n?.content || []) collectImages(c, out); }

export async function exportDocx(title: string, doc: J, page: any = {}, vars: Record<string, any> = {}): Promise<Blob> {
  const d: any = await import("docx");
  const srcs = new Set<string>(); collectImages(doc, srcs); const images = new Map<string, ArrayBuffer>();
  for (const s of srcs) { try { const r = await fetch(s, { credentials: "same-origin" }); if (r.ok) images.set(s, await r.arrayBuffer()); } catch { /* skip unreachable images */ } }
  const children = await blocks(doc.content || [], d, vars, { images });
  const mm = (v: number) => Math.round(v * 56.6929); // twips
  const [w, h] = page.size === "Letter" ? [215.9, 279.4] : [210, 297];
  const footerChildren = page.page_numbers === false && !page.footer_text ? [] : [new d.Paragraph({ alignment: "right", children: page.footer_text && !/\{page\}/.test(page.footer_text) ? [new d.TextRun(page.footer_text)] : [new d.TextRun("Page "), new d.TextRun({ children: [d.PageNumber.CURRENT] }), new d.TextRun(" of "), new d.TextRun({ children: [d.PageNumber.TOTAL_PAGES] })] })];
  const document = new d.Document({
    title, creator: "Wigmore Doc",
    numbering: { config: [{ reference: "ul", levels: [0, 1, 2].map(l => ({ level: l, format: d.LevelFormat.BULLET, text: "•", alignment: "left", style: { paragraph: { indent: { left: 720 * (l + 1), hanging: 360 } } } })) },
      { reference: "ol", levels: [0, 1, 2].map(l => ({ level: l, format: d.LevelFormat.DECIMAL, text: `%${l + 1}.`, alignment: "left", style: { paragraph: { indent: { left: 720 * (l + 1), hanging: 360 } } } })) }] },
    sections: [{ properties: { page: { size: { width: mm(w), height: mm(h), orientation: page.orientation === "landscape" ? d.PageOrientation.LANDSCAPE : d.PageOrientation.PORTRAIT }, margin: { top: mm(page.margin_mm ?? 20), bottom: mm(page.margin_mm ?? 20), left: mm(page.margin_mm ?? 20), right: mm(page.margin_mm ?? 20) } } },
      headers: page.header_text ? { default: new d.Header({ children: [new d.Paragraph({ children: [new d.TextRun({ text: page.header_text, size: 16, color: "6b6f70" })] })] }) } : undefined,
      footers: footerChildren.length ? { default: new d.Footer({ children: footerChildren }) } : undefined,
      children }],
  });
  return d.Packer.toBlob(document);
}

/** .docx → editor-ready HTML. Images are uploaded via `upload` and referenced by URL. */
const esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const unxml = (t: string) => t.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, "&");
const attr = (tag: string, name: string) => unxml((tag.match(new RegExp(`${name}="([^"]*)"`)) || [])[1] || "");
const INS = "\uE000", DEL = "\uE002", END_INS = "\uE001", END_DEL = "\uE003", SEP = "\uE005";

/** Pre-processes word/document.xml so Word's tracked changes survive mammoth: text inside <w:ins>
 *  and <w:del> is wrapped in private-use sentinels (with the author index), and deletions are made
 *  visible to mammoth. The sentinels become <ins>/<del data-change> marks after conversion. */
export function markTrackedChanges(xml: string, authors: string[]): string {
  const idx = (tag: string) => { const a = attr(tag, "w:author") || "Word"; let i = authors.indexOf(a); if (i < 0) { authors.push(a); i = authors.length - 1; } return i; };
  xml = xml.replace(/(<w:ins\b[^>]*>)([\s\S]*?)<\/w:ins>/g, (_m, open, body) => { const i = idx(open); return body.replace(/(<w:t(?:\s[^>]*)?>)([\s\S]*?)(<\/w:t>)/g, (_x: string, a: string, t: string, b: string) => `${a}${INS}${i}${SEP}${t}${END_INS}${b}`); });
  xml = xml.replace(/<w:del\b([^>]*)>([\s\S]*?)<\/w:del>/g, (_m, attrs, body) => { const i = idx(`<w:del${attrs}>`); return body.replace(/<w:delText(\s[^>]*)?>([\s\S]*?)<\/w:delText>/g, (_x: string, a: string, t: string) => `<w:t${a || ""}>${DEL}${i}${SEP}${t}${END_DEL}</w:t>`); });
  return xml;
}
export function sentinelsToMarks(html: string, authors: string[], at: string): { html: string; count: number } {
  let n = 0;
  const rep = (kind: "ins" | "del", open: string, close: string) => (h: string) => h.replace(new RegExp(`${open}(\\d+)${SEP}([\\s\\S]*?)${close}`, "g"), (_m, i, t) => { n++; const a = esc(authors[+i] || "Word"); return `<${kind} data-change="${kind === "ins" ? "insertion" : "deletion"}" data-change-id="docx-${kind}-${n}" data-author="${a}" data-at="${at}">${t}</${kind}>`; });
  html = rep("del", DEL, END_DEL)(rep("ins", INS, END_INS)(html));
  return { html, count: n };
}
/** Text of Word headers/footers (first non-empty), for page_settings.header_text / footer_text. */
export function headerFooterText(files: Record<string, Uint8Array>): { header?: string; footer?: string } {
  const dec = new TextDecoder(); const out: { header?: string; footer?: string } = {};
  for (const kind of ["header", "footer"] as const) {
    const names = Object.keys(files).filter(f => new RegExp(`^word/${kind}\\d*\\.xml$`).test(f)).sort();
    for (const n of names) {
      const xml = dec.decode(files[n]);
      // PAGE / NUMPAGES fields become the renderer's {page} / {pages} placeholders
      const withFields = xml.replace(/<w:instrText[^>]*>\s*PAGE\s*<\/w:instrText>/g, "<w:t>{page}</w:t>").replace(/<w:instrText[^>]*>\s*NUMPAGES\s*<\/w:instrText>/g, "<w:t>{pages}</w:t>").replace(/<w:fldSimple[^>]*w:instr="\s*PAGE\s*"[^>]*>[\s\S]*?<\/w:fldSimple>/g, "<w:t>{page}</w:t>").replace(/<w:fldSimple[^>]*w:instr="\s*NUMPAGES\s*"[^>]*>[\s\S]*?<\/w:fldSimple>/g, "<w:t>{pages}</w:t>");
      const text = [...withFields.matchAll(/<w:t(?:\s[^>]*)?>([\s\S]*?)<\/w:t>/g)].map(m => unxml(m[1])).join("").replace(/\s+/g, " ").trim().replace(/\{page\}\d+/g, "{page}").replace(/\{pages\}\d+/g, "{pages}");
      if (text) { out[kind] = text.slice(0, 200); break; }
    }
  }
  return out;
}
/** Word comments (word/comments.xml) keyed by id, with author and text. */
export function wordComments(files: Record<string, Uint8Array>): { id: string; author: string; text: string; anchor: string }[] {
  const f = files["word/comments.xml"]; if (!f) return [];
  const xml = new TextDecoder().decode(f); const doc = files["word/document.xml"] ? new TextDecoder().decode(files["word/document.xml"]) : "";
  return [...xml.matchAll(/<w:comment\b([^>]*)>([\s\S]*?)<\/w:comment>/g)].map(m => {
    const id = attr(`<x${m[1]}>`, "w:id"); const text = [...m[2].matchAll(/<w:t(?:\s[^>]*)?>([\s\S]*?)<\/w:t>/g)].map(x => unxml(x[1])).join("").trim();
    const range = doc.match(new RegExp(`<w:commentRangeStart[^>]*w:id="${id}"[^>]*/>([\\s\\S]*?)<w:commentRangeEnd[^>]*w:id="${id}"`));
    const anchor = range ? [...range[1].matchAll(/<w:t(?:\s[^>]*)?>([\s\S]*?)<\/w:t>/g)].map(x => unxml(x[1])).join("").trim() : "";
    return { id, author: attr(`<x${m[1]}>`, "w:author") || "Word", text, anchor };
  }).filter(c => c.text);
}

export type DocxImport = { html: string; messages: string[]; trackedChanges: number; comments: { id: string; author: string; text: string; anchor: string }[]; header?: string; footer?: string };

export async function importDocx(file: File, upload: (f: File) => Promise<string>): Promise<DocxImport> {
  const mammoth: any = await import("mammoth"); const { unzipSync, zipSync, strToU8, strFromU8 } = await import("fflate");
  const files = unzipSync(new Uint8Array(await file.arrayBuffer()));
  const authors: string[] = [];
  if (files["word/document.xml"]) files["word/document.xml"] = strToU8(markTrackedChanges(strFromU8(files["word/document.xml"]), authors));
  const patched = zipSync(files);
  const input: any = { arrayBuffer: patched.buffer.slice(patched.byteOffset, patched.byteOffset + patched.byteLength) };
  const B = (globalThis as any).Buffer; if (B && typeof window === "undefined") input.buffer = B.from(patched); // mammoth's Node build reads `buffer`
  const res = await mammoth.convertToHtml(input, {
    convertImage: mammoth.images.imgElement(async (img: any) => { const b64 = await img.read("base64"); const bin = Uint8Array.from(atob(b64), c => c.charCodeAt(0)); const url = await upload(new File([bin], "image." + (img.contentType.split("/")[1] || "png"), { type: img.contentType })); return { src: url }; }),
  });
  const { html, count } = sentinelsToMarks(res.value, authors, new Date().toISOString());
  const hf = headerFooterText(files);
  return { html, messages: (res.messages || []).map((m: any) => m.message), trackedChanges: count, comments: wordComments(files), ...hf };
}
