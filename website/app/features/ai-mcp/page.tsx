import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/ai-mcp/";
export const metadata = meta(PATH, "AI & MCP", "Grounded AI answers that must cite your documents, AI search and data extraction with human confirmation, and an MCP server that lets Claude work in Wigmore Doc with your permissions and explicit confirmation for external actions.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="AI & MCP"
      title="AI & MCP"
      lead="AI that answers from your own documents and shows its sources — and an MCP server so Claude can draft, quote and track work in Wigmore Doc with the permissions you give it."
      rows={[
        { eyebrow: "Grounded answers", title: "Answers must cite your documents", shot: "dashboard",
          caption: "The AI assistant is available from the main navigation.",
          body: <p>Ask a question about your contracts or proposals and every sentence of the answer must cite a passage from a document you can read. Answers without valid citations are rejected; an extractive fallback quotes the passages instead.</p>,
          points: ["AI search with CSV export", "Data extraction with source excerpts and human confirmation", "Renewal and expiry alerts", "AI never sets prices: totals always come from the quote engine"] },
        { eyebrow: "MCP", title: "Claude, working inside your permissions", shot: "developer-mcp",
          body: <p>The Wigmore Doc MCP server exposes documents, templates, quotes, signing, contracts, deal rooms, reports and workflows to Claude Desktop, Claude Code or any MCP client. It acts only through an API key, so the key’s organisation, role and scopes limit everything it can do.</p>,
          points: ["Sending, reminding, approving and deleting require explicit confirmation", "An agent cannot approve its own quote", "Every call is attributed to the key in the audit trail", "Runs locally (stdio) or remotely over HTTP with per-request keys"] },
      ]}
      limits={[
        "Answer quality depends on the AI model your deployment uses; the citation check rejects ungrounded answers but does not make a weak model better.",
        "AI requests are included up to the fair-use limit for your plan; Starter does not include the AI assistant.",
      ]}
      plan="The AI assistant and MCP server are on Growth and Business."
    />
  );
}
