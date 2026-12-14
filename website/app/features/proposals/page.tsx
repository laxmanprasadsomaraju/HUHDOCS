import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/proposals/";
export const metadata = meta(PATH, "Proposals & editor", "Build proposals in a block editor with templates, merge fields, conditional content, a content library, engine-calculated pricing tables and exact PDF output.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="Proposals & editor"
      title="Proposals & editor"
      lead="A block editor for proposals, quotes and contracts, with templates your team can reuse and pricing that always comes from the quote engine."
      rows={[
        { eyebrow: "Editor", title: "Write with blocks, not formatting fights", shot: "editor",
          body: <p>Drag blocks from the palette or use the slash menu: headings, tables, columns, cover pages, page and section breaks (including landscape sections), images, video embeds, pricing tables, payment blocks and signature fields.</p>,
          points: ["Merge fields such as {{client.company}} filled in preview, PDF and signing", "Conditional content that shows or hides by field value", "Find and replace, outline, word count and zoom", "Live co-editing with presence"] },
        { eyebrow: "Templates", title: "Templates and an approved content library", shot: "templates",
          body: <p>Start from a template gallery, set recipient roles and default settings (reminders, expiry, signing order, signer authentication) on the template, and insert approved clauses from the content library.</p>,
          points: ["Template roles become recipients when a document is created", "Folders and tags", "Approval-required flags on sensitive templates"] },
        { eyebrow: "Business blocks", title: "Fields, signatures and pricing in the document", shot: "editor-blocks",
          body: <p>Pricing tables are rows calculated by the quote engine, not editable numbers. Signature, initials, text, date, checkbox and dropdown fields are assigned to recipients.</p> },
        { eyebrow: "Import & output", title: "Bring in Word and PDF files, send out exact PDFs", shot: "pdf-fields",
          body: <p>Import DOCX (including Word tracked changes, comments, headers and footers) or upload a PDF and place fields on it. PDFs are rendered with headers, footers and “Page N of M”, and you can download DOCX too.</p> },
      ]}
      limits={[
        "The editor shows page sheets with page-break guides rather than true paginated layout while you type; the PDF has exact pages.",
        "The editor view and the PDF share one renderer but are not pixel-identical.",
        "There is no Microsoft Word add-in. DOCX import and export work, including tracked changes and comments.",
      ]}
      plan="Proposals, templates and pricing tables are on every plan, including Starter."
    />
  );
}
