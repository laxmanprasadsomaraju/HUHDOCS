#!/usr/bin/env python3
"""Generates the three built-in Quick Sign templates (PDF + field layout JSON).

Output: backend/assets/sign-templates/<slug>.pdf and <slug>.json. The JSON holds the
template name, its parties (roles) and fields with coordinates as fractions of the page
(origin top-left), exactly what the Quick Sign builder stores. Re-run after editing text:
    python3 scripts/gen-sign-templates.py
The PDFs are original text written for Wigmore Doc. They are starting points, not legal advice.
"""
import json, os
from reportlab.lib.pagesizes import A4
from reportlab.pdfgen import canvas
from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import Paragraph, Frame
from reportlab.lib.colors import HexColor

OUT = os.path.join(os.path.dirname(__file__), "..", "backend", "assets", "sign-templates")
W, H = A4
INK = HexColor("#17191a"); MUTED = HexColor("#5f6366"); RULE = HexColor("#b9bdc0")
body = ParagraphStyle("b", fontName="Helvetica", fontSize=9.6, leading=13.6, textColor=INK)
num = ParagraphStyle("n", parent=body, fontName="Helvetica-Bold")

class Doc:
    def __init__(self, slug, title, subtitle, roles):
        self.slug, self.title, self.roles = slug, title, roles
        self.c = canvas.Canvas(os.path.join(OUT, f"{slug}.pdf"), pagesize=A4, invariant=1)
        self.c.setTitle(title); self.c.setAuthor("Wigmore Doc template library"); self.c.setCreator("Wigmore Doc")
        self.fields = []; self.page = 1
        c = self.c
        c.setFont("Helvetica-Bold", 8.5); c.setFillColor(MUTED); c.drawString(56, H - 50, "WIGMORE DOC · TEMPLATE LIBRARY")
        c.setFont("Helvetica-Bold", 20); c.setFillColor(INK); c.drawString(56, H - 82, title)
        c.setFont("Helvetica", 9.5); c.setFillColor(MUTED); c.drawString(56, H - 100, subtitle)
        c.setStrokeColor(RULE); c.line(56, H - 112, W - 56, H - 112)
        self.y = H - 130

    def clauses(self, items):
        for i, (head, text) in enumerate(items, 1):
            p = Paragraph(f"<b>{i}. {head}.</b> {text}", body)
            w, h = p.wrap(W - 112, 400)
            p.drawOn(self.c, 56, self.y - h); self.y -= h + 7

    def field(self, role, kind, label, x, y, w, h, required=True, **extra):
        """x, y = top-left in points (y measured from the top of the page)."""
        f = {"role": role, "kind": kind, "label": label, "page": self.page, "x": round(x / W, 6), "y": round(y / H, 6),
             "w": round(w / W, 6), "h": round(h / H, 6), "required": required}
        f.update(extra); self.fields.append(f)

    def line_field(self, role, kind, label, x, ytop, w, h=18, caption=None, **extra):
        c = self.c
        c.setStrokeColor(RULE); c.line(x, H - (ytop + h), x + w, H - (ytop + h))
        c.setFont("Helvetica", 7.5); c.setFillColor(MUTED); c.drawString(x, H - (ytop + h + 10), caption or label)
        self.field(role, kind, label, x, ytop, w, h, **extra)

    def checkbox(self, role, label, x, ytop, text, required=True):
        c = self.c
        c.setStrokeColor(RULE); c.rect(x, H - (ytop + 11), 11, 11)
        c.setFont("Helvetica", 9); c.setFillColor(INK); c.drawString(x + 17, H - (ytop + 9), text)
        self.field(role, "checkbox", label, x, ytop, 11, 11, required=required)

    def party_heading(self, x, ytop, text):
        self.c.setFont("Helvetica-Bold", 8); self.c.setFillColor(MUTED); self.c.drawString(x, H - ytop, text.upper())

    def save(self):
        c = self.c
        c.setFont("Helvetica", 7); c.setFillColor(MUTED)
        c.drawString(56, 30, f"{self.title} · template from the Wigmore Doc library · review before use; not legal advice")
        c.drawRightString(W - 56, 30, f"Page {self.page} of {self.page}")
        c.save()
        with open(os.path.join(OUT, f"{self.slug}.json"), "w") as fh:
            json.dump({"slug": self.slug, "name": self.title, "roles": self.roles, "fields": self.fields}, fh, indent=1)

def signature_columns(d, top, extra_left=None, extra_right=None):
    L, R, CW = 56, 316, 223
    a, b = d.roles[0], d.roles[1]
    d.party_heading(L, top, a); d.party_heading(R, top, b)
    y = top + 10
    d.line_field(a, "name", "Full name", L, y, CW); d.line_field(b, "name", "Full name", R, y, CW)
    y += 36
    d.line_field(a, "text", "Title / role", L, y, CW, required=False); d.line_field(b, "text", "Title / role", R, y, CW, required=False)
    y += 36
    if extra_left or extra_right:
        for side, x, role in ((extra_left, L, a), (extra_right, R, b)):
            if side: side(d, x, y, CW, role)
        y += 36
    d.line_field(a, "signature", "Signature", L, y, CW, h=34); d.line_field(b, "signature", "Signature", R, y, CW, h=34)
    y += 52
    d.line_field(a, "date", "Date", L, y, 120); d.line_field(b, "date", "Date", R, y, 120)
    return y + 30

os.makedirs(OUT, exist_ok=True)

# 1. Mutual NDA ---------------------------------------------------------------
d = Doc("mutual-nda", "Mutual Non-Disclosure Agreement", "For sharing confidential information while evaluating a business relationship.", ["Company", "Counterparty"])
d.clauses([
    ("Purpose", "The parties wish to share confidential information to evaluate a possible business relationship (the “Purpose”)."),
    ("Confidential information", "Any non-public information disclosed by either party, in any form, that is marked confidential or would reasonably be understood to be confidential."),
    ("Obligations", "The receiving party will use confidential information only for the Purpose, protect it with at least reasonable care, and share it only with people who need to know it and are bound by similar duties."),
    ("Exclusions", "Information that is or becomes public through no fault of the receiving party, was already known to it, is independently developed, or is lawfully received from a third party."),
    ("Compelled disclosure", "If disclosure is required by law, the receiving party will give prompt notice where lawful and disclose only what is required."),
    ("Return or destruction", "On request, the receiving party will return or destroy confidential information, except copies kept under a legal or routine backup obligation."),
    ("Term", "This agreement lasts two years from the date of the last signature; confidentiality duties survive for three years after it ends."),
    ("No licence", "No rights or licences are granted except as stated. Nothing obliges either party to proceed with any transaction."),
    ("Governing law", "This agreement is governed by the laws of Ireland, and the Irish courts have exclusive jurisdiction."),
])
yt = (H - d.y) + 26
d.line_field("Company", "text", "Company legal name", 56, yt, 223)
d.line_field("Counterparty", "text", "Counterparty legal name", 316, yt, 223)
top = yt + 52
signature_columns(d, top)
d.save()

# 2. Freelance services agreement ---------------------------------------------
d = Doc("services-agreement", "Freelance Services Agreement", "For a client engaging an independent contractor for a defined piece of work.", ["Client", "Contractor"])
d.clauses([
    ("Services", "The Contractor will deliver the services described in the statement of work agreed in writing between the parties."),
    ("Fees", "The Client pays the day rate stated below. The Contractor invoices monthly in arrears and invoices are due within 30 days."),
    ("Expenses", "Pre-approved, reasonable expenses are reimbursed at cost with receipts."),
    ("Independent contractor", "The Contractor is not an employee, is responsible for their own tax and insurance, and may work for others."),
    ("Intellectual property", "On full payment, the Contractor assigns to the Client the rights in deliverables created specifically for the Client, keeping pre-existing tools and know-how."),
    ("Confidentiality", "Each party keeps the other's confidential information confidential during and after the engagement."),
    ("Liability", "Except for breach of confidentiality, each party's total liability is limited to the fees paid in the previous 12 months."),
    ("Termination", "Either party may end this agreement with 14 days' written notice. Work completed up to that date is paid."),
    ("Governing law", "This agreement is governed by the laws of Ireland."),
])
top = (H - d.y) + 14
def rate(d, x, y, w, role):
    d.line_field(role, "number", "Day rate (EUR)", x, y, 100)
    d.line_field(role, "phone", "Phone", x + 112, y, w - 112)
def client_extra(d, x, y, w, role):
    d.line_field(role, "text", "Company name", x, y, w)
signature_columns(d, top, extra_left=client_extra, extra_right=rate)
yb = top + 10 + 36 * 3 + 52 + 48
d.checkbox("Client", "Accept payment terms", 56, yb, "The Client accepts the 30-day payment terms.")
d.line_field("Contractor", "file", "Insurance certificate", 316, yb - 4, 223, caption="Insurance certificate (optional attachment)", required=False)
d.save()

# 3. Photo & media release ----------------------------------------------------
d = Doc("media-release", "Photo and Media Release", "Consent to use photographs, video and quotes of a participant.", ["Participant", "Organisation"])
d.clauses([
    ("Consent", "The Participant allows the Organisation to record, edit and publish photographs, video, audio and quotes of the Participant taken at the event or session named below."),
    ("Uses", "Only for the uses ticked below, without payment. The Organisation will not use the material in a way that is misleading or defamatory."),
    ("Duration and withdrawal", "Consent lasts five years. The Participant may withdraw it at any time for future uses by writing to the Organisation; material already published need not be recalled."),
    ("Personal data", "The Organisation processes the material as personal data under its privacy notice and keeps it no longer than needed for the uses ticked."),
    ("Age", "The Participant confirms they are 18 or over, or a parent or guardian signs for them."),
])
L, R, CW = 56, 316, 223
y = (H - d.y) + 10
d.line_field("Participant", "text", "Event or session", L, y, 483)
y += 40
d.party_heading(L, y, "Uses (choose any)"); y += 8
d.field("Participant", "multiple", "Uses", L, y, 300, 18, options=["Website", "Social media", "Print", "Video"])
d.c.setStrokeColor(RULE); d.c.rect(L, H - (y + 18), 300, 18)
d.c.setFont("Helvetica", 7.5); d.c.setFillColor(MUTED); d.c.drawString(L, H - (y + 28), "Website · Social media · Print · Video")
y += 44
d.checkbox("Participant", "18 or over", L, y, "I am 18 or over (or the parent or guardian signing for the participant).")
y += 30
d.party_heading(L, y, "Participant"); d.party_heading(R, y, "Organisation")
y += 10
d.line_field("Participant", "name", "Full name", L, y, CW); d.line_field("Organisation", "name", "Signed for the organisation by", R, y, CW)
y += 36
d.line_field("Participant", "email", "Email", L, y, CW); d.line_field("Organisation", "text", "Organisation name", R, y, CW)
y += 36
d.line_field("Participant", "phone", "Phone", L, y, CW, required=False)
d.field("Organisation", "stamp", "Company stamp", R, y - 6, 110, 52, required=False)
d.c.setStrokeColor(RULE); d.c.rect(R, H - (y + 46), 110, 52)
d.c.setFont("Helvetica", 7.5); d.c.setFillColor(MUTED); d.c.drawString(R, H - (y + 56), "Stamp (optional)")
y += 64
d.line_field("Participant", "signature", "Signature", L, y, CW, h=34); d.line_field("Organisation", "signature", "Signature", R, y, CW, h=34)
y += 52
d.line_field("Participant", "date", "Date", L, y, 120); d.line_field("Organisation", "date", "Date", R, y, 120)
d.save()
print("ok", sorted(os.listdir(OUT)))

# e2e fixture: a DocuSeal-demo-like agreement WITHOUT fields, for upload + autodetect tests.
fx = os.path.join(os.path.dirname(__file__), "..", "frontend", "e2e", "fixtures", "design-services-agreement.pdf")
c = canvas.Canvas(fx, pagesize=A4, invariant=1); c.setTitle("Design Services Agreement")
c.setFont("Helvetica-Bold", 18); c.drawString(56, H - 80, "Design Services Agreement")
c.setFont("Helvetica", 9.5)
for i, line in enumerate(["1. Scope of work. The Studio provides concept design and material selection.", "2. Fees. The fixed design fee is EUR 18,400, invoiced 40% on signing.",
                          "3. Termination. Either party may end this agreement with 14 days' written notice."]):
    c.drawString(56, H - 120 - i * 18, line)
for x, who in ((56, "CLIENT"), (316, "STUDIO")):
    c.setFont("Helvetica-Bold", 8); c.drawString(x, H - 230, who)
    c.setStrokeColor(RULE); c.line(x, H - 262, x + 223, H - 262); c.line(x, H - 320, x + 223, H - 320)
    c.setFont("Helvetica", 7.5); c.drawString(x, H - 272, "Full name"); c.drawString(x, H - 330, "Signature")
c.save()
