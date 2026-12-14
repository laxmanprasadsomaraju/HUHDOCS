import Link from "next/link";
import { CtaBand, PageHero, SectionHead } from "@/components/Blocks";
import { Shot } from "@/components/Shot";
import { meta } from "@/lib/meta";

export const metadata = meta("/migrate-from-pandadoc/", "Migrate from PandaDoc", "The Wigmore Doc PandaDoc migration centre: preview before import, field mapping, duplicate detection, resumable runs, history and a signed-PDF archive with SHA-256 hashes.");

const MAPPING = [
  { entity: "Contacts", fields: "email, first name, last name, company, phone, title (from job_title)", dedupe: "Email address (case-insensitive)" },
  { entity: "Products", fields: "SKU, name (from title), unit price, currency, description", dedupe: "SKU" },
  { entity: "Templates", fields: "name, text content", dedupe: "Template name" },
  { entity: "Documents", fields: "name, status, completion date, signed PDF", dedupe: "PandaDoc document ID" },
];

const STEPS = [
  { t: "Provide your PandaDoc data", d: "Paste or upload an export shaped like PandaDoc’s public API list responses (contacts, products, templates and documents). Completed documents can include their signed PDF." },
  { t: "Preview — nothing is written", d: "A dry run validates every row and shows what would be created, what would be skipped as a duplicate and what is invalid, with the reason for each item." },
  { t: "Map fields", d: "Keep the default mapping or point any target field at a different PandaDoc field, including nested fields." },
  { t: "Import", d: "Each item is processed and recorded with its result: created, skipped as a duplicate, or failed with a message." },
  { t: "Resume", d: "If a run stops part-way or some items fail, resume it: only pending and failed items are retried, so nothing is imported twice." },
  { t: "Review the history", d: "Every run is kept with its summary by entity and status, and the import is recorded in your audit trail." },
];

export default function Page() {
  return (
    <>
      <PageHero eyebrow="Switching" title="Migrate from PandaDoc" lead="A built-in migration centre that previews before it writes, maps your fields, skips duplicates, resumes where it stopped and archives your signed PDFs unchanged." />
      <section className="section">
        <div className="wrap split">
          <div>
            <h2>How a migration runs</h2>
            <ol>{STEPS.map((s) => <li key={s.t}><strong>{s.t}.</strong> {s.d}</li>)}</ol>
          </div>
          <Shot id="migration-centre" />
        </div>
      </section>
      <section className="section alt" aria-labelledby="mapping">
        <div className="wrap">
          <SectionHead eyebrow="Mapping and duplicates" title="What comes across, and how duplicates are found" id="mapping" />
          <div className="table-wrap" tabIndex={0} role="region" aria-label="Table (scrolls sideways on small screens)">
            <table className="t wide">
              <thead><tr><th scope="col">Entity</th><th scope="col">Default fields</th><th scope="col">Duplicate check</th></tr></thead>
              <tbody>{MAPPING.map((m) => <tr key={m.entity}><th scope="row">{m.entity}</th><td>{m.fields}</td><td>{m.dedupe}</td></tr>)}</tbody>
            </table>
          </div>
        </div>
      </section>
      <section className="section" aria-labelledby="archive">
        <div className="wrap grid g2">
          <div>
            <h2 id="archive">Signed-PDF archive</h2>
            <p>For completed PandaDoc documents that include their signed PDF, the file is stored byte-for-byte, its SHA-256 hash is recorded on the document, and the import is written to your hash-chained audit trail.</p>
            <p>The original signature evidence remains PandaDoc’s: Wigmore Doc archives the signed PDF, it does not re-sign it. Completed documents without a PDF are imported as metadata so you can upload the PDF later.</p>
          </div>
          <div>
            <h2>What does not come across</h2>
            <ul>
              <li>Template layout and content blocks: PandaDoc’s API does not expose them, so templates import as text for you to rebuild.</li>
              <li>Pricing-table formulas, workspaces and folders.</li>
              <li>Recurring billing on products: products import as one-time charges, so review recurring items after import.</li>
            </ul>
            <div className="notice mt-24" role="note">
              <p><strong>How long does it take?</strong> We will publish typical migration times once we have measured real customer migrations. Until then we would rather not guess.</p>
            </div>
          </div>
        </div>
      </section>
      <section className="section tight alt">
        <div className="wrap">
          <p className="mb-0">Comparing costs first? See <Link href="/compare/pandadoc/">Wigmore Doc and PandaDoc</Link>. Migration is included on the Growth and Business plans. Need a hand? <Link href="/demo/">Book a demo</Link> and bring a sample export.</p>
          <p className="small muted mt-8 mb-0">Import directly from PandaDoc’s live API with an API key has been tested with fixture data; verification with a live PandaDoc account is in progress.</p>
        </div>
      </section>
      <CtaBand />
    </>
  );
}
