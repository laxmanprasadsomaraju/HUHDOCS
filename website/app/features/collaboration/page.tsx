import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/collaboration/";
export const metadata = meta(PATH, "Collaboration & redlining", "Suggesting mode with accept and reject, anchored comments and @mentions, version history and redline PDFs, real-time co-editing, and approvals that lock the document.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="Collaboration & redlining"
      title="Collaboration & redlining"
      lead="Negotiate inside the document: tracked suggestions, anchored comments, version comparisons and a redline PDF, with live co-editing for your team."
      rows={[
        { eyebrow: "Suggesting mode", title: "Every change attributed and reversible", shot: "track-changes-suggesting",
          body: <p>Switch to suggesting mode and insertions and deletions are tracked by author. A document cannot be sent while suggestions are pending.</p>,
          points: ["Accept or reject each suggestion", "Comments anchored to text ranges, with @mentions", "Word tracked changes and comments preserved on DOCX import"] },
        { eyebrow: "Versions", title: "Compare versions and export a redline", shot: "redline",
          body: <p>Version history with diff and restore, a negotiation history beside the document, and a redline PDF between any two versions.</p> },
        { eyebrow: "Review", title: "Reviewers resolve, approvals lock", shot: "track-changes-resolved",
          body: <p>Managers accept or reject suggestions. Requesting approval or sending freezes the document; non-draft documents are read-only for everyone, including live editors.</p> },
        { eyebrow: "Live", title: "Co-edit in real time", shot: "live-collaboration",
          body: <p>Multiple people edit the same document at once with presence. Permissions are re-checked on open connections: if someone’s role is downgraded or removed, their editor follows within seconds.</p> },
      ]}
      limits={[
        "True paginated layout while editing is not available; the editor shows page sheets and the PDF has exact pages.",
        "There is no Microsoft Word add-in.",
      ]}
      plan="Track changes and redlining are on Growth and Business."
    />
  );
}
