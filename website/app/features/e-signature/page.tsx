import { FeaturePage } from "@/components/FeaturePage";
import { meta } from "@/lib/meta";

const PATH = "/features/e-signature/";
export const metadata = meta(PATH, "E-signature", "Simple electronic signatures with signing order, in-person signing, delegation, reminders, expiry, a signature certificate and a hash-chained audit trail. No envelope caps, subject to fair use.");

export default function Page() {
  return (
    <FeaturePage
      path={PATH}
      eyebrow="E-signature"
      title="E-signature"
      lead="Simple electronic signatures (SES) with a certificate and a tamper-evident audit trail. No envelope caps: sending is covered by the fair-use policy."
      rows={[
        { eyebrow: "Signing", title: "A signing page that works on any device", shot: "signing-page",
          body: <p>Signers type, draw or upload a signature, consent to electronic records, and see the document’s SHA-256 hash. No signer account is needed.</p>,
          points: ["Signing order and roles", "Access-code and email one-time passcode checks", "Automatic reminders and expiry", "Bulk send"] },
        { eyebrow: "Uploaded PDFs", title: "Place fields on any PDF", shot: "pdf-fields",
          body: <p>Upload an existing PDF and place signature, initials, text, date, checkbox, radio and dropdown fields for each recipient. Rotated pages and crop boxes are handled, and fields are flattened into the signed PDF.</p> },
        { eyebrow: "Changes of plan", title: "Delegation, reassignment and in-person signing", shot: "signing-delegate",
          body: <p>A signer can delegate to a colleague, the sender can reassign a signer who has not signed yet, and a host can run a 30-minute in-person signing session. Every change is written to the audit trail.</p> },
        { eyebrow: "Evidence", title: "Certificate and audit trail", shot: "recipient-mobile", phone: true,
          body: <p>When signing completes, the revision is frozen and hashed, a certificate page is produced, and every event is recorded in a hash-chained, append-only audit log that detects tampering. Download the signed PDF, a bulk ZIP with manifest, or — on the Business plan — the audit trail as CSV.</p> },
      ]}
      limits={[
        "Signatures are simple electronic signatures (SES). Advanced (AES) and qualified (QES) electronic signatures are not offered.",
        "Knowledge-based authentication (KBA) is not offered.",
        "SMS passcodes (Twilio) and ID checks (Stripe Identity) are built but awaiting verification with live accounts; they will be charged at provider cost plus a published margin.",
        "Whether an SES is appropriate for a given contract is a legal question for you and your advisers.",
      ]}
      plan="E-signature is on every plan, without envelope caps, subject to the fair-use policy."
    />
  );
}
