# DocuSeal demo flow vs Wigmore Doc (2026-12-19)

Source: owner's 15 screenshots of the docuseal.com demo video (0:08–0:54). Wigmore status from code on `phase4@3fb5aad` and the Playwright run of 2026-12-15 (120/120); the app was not re-run on 2026-12-19 (sandbox services down).

| # | DocuSeal step | Wigmore Doc | Status |
|---|---|---|---|
| 1 | New template: upload or Google Drive, name, folder | Documents → Upload PDF/DOCX opens the field editor | Works (upload). Google Drive import: missing. Reusable PDF template (one setup, many sends): missing — each upload is one document; Duplicate copies it |
| 2 | Field palette, drag onto the page | 9 types: signature, initials, date, name, email, text, checkbox, radio, dropdown; drag or click | Works (e2e `pdf-fields.spec.ts`). Missing types: number, image, file attachment, multi-select, cells, stamp, phone |
| 3 | Parties named in the editor ("Client", "Add second party") | Signer name + email must be entered in the Signers tab before fields can be assigned | Partial — extra step, parties are people not roles |
| 4 | Draw a field with the mouse; "add without drawing" | Drop/click places a default-size field, then resize | Partial — no draw-to-place |
| 5 | Field label, move, resize | Move, resize, align, duplicate, copy/paste, keyboard nudge | Works (tested) |
| 6 | Autodetect fields; right-click menu | — | Missing (keyboard shortcuts only) |
| 7 | Send: emails per party, preserve order, edit message, via phone, upload list | Send modal: message, expiry, sequential/parallel order; recipients from Signers tab | Works for email. Via phone (SMS link): missing (SMS only for verification codes). Upload list / bulk send: missing — capability flag corrected to false in 3fb5aad |
| 8 | Submissions: status per signer, copy link, sign now, view, archive, export | Status per signer, Remind, Void, in-person signing, reassign, audit trail CSV, archive | Mostly works. Copy a signer's link later: missing (shown once after sending). "Sign yourself": missing |
| 9 | Signer: step-by-step field wizard; draw/type/upload signature; disclosure | "Next field" guide + signature panel (type/draw/upload) + consent; decline and delegate too | Works (tested), but not a one-field-at-a-time wizard |
| 10 | Done: download, email a copy | Thank-you page | Missing: no download button for the signer |

Verdict: the e-signature path has about twice as many screens and decisions as DocuSeal's (signers before fields, separate Save fields, Signers/Fields/Page/Comments tabs, a large toolbar). The capabilities are mostly there; the flow is heavier.

## After Quick Sign (2026-12-19, same day)

| # | DocuSeal step | Status now |
|---|---|---|
| 1 | Upload, template reused many times | Works: Quick Sign templates; Google Drive import still missing |
| 2 | Field palette incl. number, image, file, multiple, stamp, phone | Works: 15 types (cells not built) |
| 3 | Parties named in the editor | Works |
| 4 | Draw a field with the mouse | Works |
| 5 | Move / resize / label | Works |
| 6 | Autodetect, right-click menu | Works (text-layer heuristics; scanned PDFs have no text layer) |
| 7 | Send via email / phone / upload list, preserve order, send-email toggle, edit message | Works; SMS needs SMS_PROVIDER (tested against the Twilio contract mock only) |
| 8 | Submissions: status, copy link, sign now, view, archive, export, add recipients, clone | Works |
| 9 | Guided signer steps, type/draw/upload | Works |
| 10 | Download / email a copy after signing | Works |

Evidence: backend/tests/quick_sign.rs, frontend/e2e/quick-sign.spec.ts, evidence/28-quick-sign/.
