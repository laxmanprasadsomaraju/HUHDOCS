// Email builder model: the same block shapes the server renderer (backend/src/emailrender.rs) reads.
export type BlockType = "heading" | "text" | "button" | "image" | "divider" | "spacer" | "columns" | "document" | "social";
export type Block = { id: string; type: BlockType; props: Record<string, any> };
export type Design = { blocks: Block[] };

const p = (text: string) => ({ type: "doc", content: [{ type: "paragraph", content: text ? [{ type: "text", text }] : [] }] });

export const PALETTE: { type: BlockType; label: string; hint: string }[] = [
  { type: "heading", label: "Heading", hint: "Title or section heading" },
  { type: "text", label: "Text", hint: "Rich text with links and merge tags" },
  { type: "button", label: "Button", hint: "Call to action" },
  { type: "image", label: "Image", hint: "https image, optional link" },
  { type: "document", label: "Document", hint: "Share a document as a personal link" },
  { type: "columns", label: "Two columns", hint: "Side-by-side text that stacks on phones" },
  { type: "divider", label: "Divider", hint: "Thin rule" },
  { type: "spacer", label: "Spacer", hint: "Vertical space" },
  { type: "social", label: "Social links", hint: "From your brand kit" },
];

let n = 0;
export const newId = () => `b${Date.now().toString(36)}${(n++).toString(36)}`;

export function newBlock(type: BlockType): Block {
  const props: Record<BlockType, Record<string, any>> = {
    heading: { text: "Your headline", level: 1, align: "left" },
    text: { content: p("Hi {{first_name|there}}, write your message here.") },
    button: { label: "Learn more", url: "https://", align: "left", style: "primary" },
    image: { src: "", alt: "", url: "", width: 100, align: "center" },
    document: { document_id: "", label: "View document", note: "" },
    columns: { left: p("Left column"), right: p("Right column") },
    divider: {}, spacer: { height: 24 }, social: { align: "center" },
  };
  return { id: newId(), type, props: structuredClone(props[type]) };
}

export function insertAt(blocks: Block[], index: number, b: Block): Block[] { const out = blocks.slice(); out.splice(Math.max(0, Math.min(index, out.length)), 0, b); return out; }
export function move(blocks: Block[], from: number, to: number): Block[] {
  if (from === to || from < 0 || from >= blocks.length) return blocks;
  const out = blocks.slice(); const [b] = out.splice(from, 1); out.splice(to > from ? to - 1 : to, 0, b); return out;
}
export function duplicate(blocks: Block[], index: number): Block[] { const b = blocks[index]; if (!b) return blocks; return insertAt(blocks, index + 1, { ...structuredClone(b), id: newId() }); }
export function remove(blocks: Block[], index: number): Block[] { return blocks.filter((_, i) => i !== index); }

/** Problems that would block sending or look broken, shown in the review step. */
export function lint(d: Design): string[] {
  const out: string[] = [];
  if (!d.blocks.length) out.push("The email is empty.");
  d.blocks.forEach((b, i) => {
    const at = `Block ${i + 1} (${b.type})`;
    if (b.type === "button" && !/^(https?:\/\/[^ ]+\.[^ ]+|mailto:.+@.+)$/.test(b.props.url || "")) out.push(`${at}: the button needs a full https:// link.`);
    if (b.type === "image" && !/^https:\/\//.test(b.props.src || "")) out.push(`${at}: add an https image address.`);
    if (b.type === "image" && !b.props.alt) out.push(`${at}: add alt text for screen readers and blocked images.`);
    if (b.type === "document" && !b.props.document_id) out.push(`${at}: choose which document to share.`);
  });
  return out;
}

/** Plain-text summary of a block for the outline list. */
export function summary(b: Block): string {
  const text = (doc: any): string => !doc ? "" : doc.text ? doc.text : (doc.content || []).map(text).join(" ");
  switch (b.type) {
    case "heading": return b.props.text || "";
    case "text": return text(b.props.content).slice(0, 80);
    case "columns": return `${text(b.props.left).slice(0, 30)} | ${text(b.props.right).slice(0, 30)}`;
    case "button": return `${b.props.label} → ${b.props.url}`;
    case "image": return b.props.alt || b.props.src || "No image yet";
    case "document": return b.props.label || "Document";
    case "spacer": return `${b.props.height}px`;
    default: return "";
  }
}

export const MERGE_TAGS = ["first_name", "last_name", "full_name", "email", "company", "title", "org_name", "sender_name"];
