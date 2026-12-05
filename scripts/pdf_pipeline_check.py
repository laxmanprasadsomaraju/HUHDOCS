#!/usr/bin/env python3
"""End-to-end PDF pipeline check against a running API + Gotenberg.

Creates a complex proposal (cover page, fonts, colours, an uploaded image with caption,
two-column layout, a 90-row table with merged cells that spans pages, a CPQ pricing table,
recipient fields, initials, signature, header/footer with page numbers, a landscape section,
watermark), exports it as PDF and checks:
  * the renderer reported by the API is Gotenberg (not the fallback)
  * page count, page sizes (portrait A4 + landscape A4 section)
  * fonts are embedded (pdffonts)
  * header text, "Page N of M" footer and repeated table header appear on every table page
  * the image is present (pdfimages)
Writes evidence (PDF, PNG pages, JSON report) to evidence/03-pdf/.

Usage: API=http://localhost:8080 python3 scripts/pdf_pipeline_check.py
"""
import io, json, os, re, subprocess, sys, time, urllib.request, http.cookiejar, uuid
from pathlib import Path

API = os.environ.get("API", "http://localhost:8080")
OUT = Path(__file__).resolve().parent.parent / "evidence" / "03-pdf"
OUT.mkdir(parents=True, exist_ok=True)
cj = http.cookiejar.CookieJar()
op = urllib.request.build_opener(urllib.request.ProxyHandler({}), urllib.request.HTTPCookieProcessor(cj))

def csrf():
    return next((c.value for c in cj if c.name == "wd_csrf"), "")

def call(method, path, body=None, raw=False, headers=None):
    h = {"x-csrf-token": csrf(), **(headers or {})}
    data = None
    if isinstance(body, bytes):
        data = body
    elif body is not None:
        data = json.dumps(body).encode(); h["content-type"] = "application/json"
    req = urllib.request.Request(API + "/api/v1" + path, data=data, method=method, headers=h)
    r = op.open(req, timeout=120)
    return r if raw else json.loads(r.read() or b"null")

def png_bytes():
    from PIL import Image, ImageDraw
    im = Image.new("RGB", (900, 420), (31, 58, 46)); d = ImageDraw.Draw(im)
    for i in range(0, 900, 60): d.rectangle([i, 300 - (i % 240), i + 40, 420], fill=(168, 131, 74))
    d.text((30, 30), "Wigmore Doc - Q4 rollout plan", fill=(255, 255, 255))
    b = io.BytesIO(); im.save(b, "PNG"); return b.getvalue()

def multipart(name, filename, content, mime):
    bnd = uuid.uuid4().hex
    body = (f"--{bnd}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{filename}\"\r\nContent-Type: {mime}\r\n\r\n").encode() + content + f"\r\n--{bnd}--\r\n".encode()
    return body, {"content-type": f"multipart/form-data; boundary={bnd}"}

def t(text, *marks):
    n = {"type": "text", "text": text}
    if marks: n["marks"] = list(marks)
    return n

def p(*c, align=None):
    n = {"type": "paragraph", "content": list(c)}
    if align: n["attrs"] = {"textAlign": align}
    return n

def h(level, text): return {"type": "heading", "attrs": {"level": level}, "content": [t(text)]}

def cell(text, header=False, **attrs):
    return {"type": "tableHeader" if header else "tableCell", "attrs": attrs, "content": [p(t(text))]}

def main():
    call("POST", "/auth/login", {"email": "demo@wigmore.dev", "password": "WigmoreDemo2025!"})
    body, hdr = multipart("file", "plan.png", png_bytes(), "image/png")
    img = call("POST", "/assets", body, headers=hdr)
    rows = [{"type": "tableRow", "content": [cell("Phase", True, colwidth=[140]), cell("Deliverable", True, colwidth=[300]), cell("Owner", True), cell("Week", True)]}]
    for i in range(1, 91):
        r = [cell(f"Phase {(i - 1) // 10 + 1}", rowspan=10)] if (i - 1) % 10 == 0 else []
        r += [cell(f"Deliverable {i}: configure, test and document workstream item {i}"), cell(["Wigmore", "Client", "Joint"][i % 3]), cell(f"W{i // 4 + 1}")]
        rows.append({"type": "tableRow", "content": r})
    rows.append({"type": "tableRow", "content": [cell("Total effort", colspan=3, backgroundColor="#f1ede4"), cell("26 weeks", backgroundColor="#f1ede4")]})
    content = {"type": "doc", "content": [
        {"type": "coverPage", "attrs": {"background": "#f6f3ec"}, "content": [h(1, "Digital Workplace Proposal"), p(t("Prepared for "), {"type": "variable", "attrs": {"name": "client.company"}}), p(t("Confidential", {"type": "italic"}))]},
        h(1, "1. Executive summary"),
        p(t("This proposal sets out a "), t("phased rollout", {"type": "bold"}), t(" of the Wigmore platform with "), t("measurable outcomes", {"type": "textStyle", "attrs": {"color": "#a8834a", "fontFamily": "Georgia, serif", "fontSize": "13pt"}}), t(". "), t("Highlighted risk items", {"type": "highlight", "attrs": {"color": "#fde68a"}}), t(" are covered in section 4.")),
        {"type": "image", "attrs": {"src": img["url"], "alt": "Rollout plan chart", "width": 520, "align": "center", "caption": "Figure 1. Rollout plan by phase"}},
        {"type": "columns", "attrs": {"widths": "2fr 1fr"}, "content": [
            {"type": "column", "content": [h(3, "Scope"), {"type": "bulletList", "content": [{"type": "listItem", "content": [p(t(x))]} for x in ["Document automation", "CPQ and approvals", "E-signature", "Reporting"]]}]},
            {"type": "column", "content": [h(3, "Checklist"), {"type": "taskList", "content": [{"type": "taskItem", "attrs": {"checked": c}, "content": [p(t(x))]} for x, c in [("Kick-off", True), ("Data migration", False)]]}]}]},
        {"type": "pageBreak"},
        h(2, "2. Delivery plan"),
        {"type": "table", "content": rows},
        h(2, "3. Investment"),
        {"type": "pricingTable", "attrs": {"rows": [["Platform licence (25 seats)", "25", "€45.00", "€1,125.00"], ["Onboarding package", "1", "€4,500.00", "€4,500.00"]], "total": "€6,918.75", "note": "Calculated by the CPQ engine (cpq-1.1.0), incl. 23% VAT"}},
        {"type": "sectionBreak", "attrs": {"orientation": "landscape"}},
        h(2, "4. Risk register (landscape section)"),
        {"type": "table", "content": [{"type": "tableRow", "content": [cell(x, True) for x in ["Risk", "Likelihood", "Impact", "Mitigation", "Owner", "Status"]]}] + [{"type": "tableRow", "content": [cell(f"Risk {i}"), cell("Medium"), cell("High"), cell("Weekly steering review and fallback plan"), cell("PMO"), cell("Open")]} for i in range(1, 9)]},
        {"type": "sectionBreak", "attrs": {"orientation": "portrait"}},
        h(2, "5. Acceptance"),
        {"type": "formField", "attrs": {"label": "Purchase order number", "kind": "text", "required": True, "role": "Client"}},
        {"type": "formField", "attrs": {"label": "Start date", "kind": "date", "required": True, "role": "Client"}},
        {"type": "formField", "attrs": {"label": "I accept the terms", "kind": "checkbox", "required": True, "role": "Client"}},
        {"type": "initialsField", "attrs": {"role": "Client"}},
        {"type": "signatureField", "attrs": {"role": "Client signature"}},
    ]}
    doc = call("POST", "/documents", {"title": "PDF pipeline check — complex proposal", "content": content})
    page = {"size": "A4", "margin_mm": 18, "header_text": "Wigmore Doc · Digital Workplace Proposal", "footer_text": "Page {page} of {pages}", "watermark_text": "DRAFT", "page_numbers": True}
    d = call("GET", f"/documents/{doc['id']}")
    call("PUT", f"/documents/{doc['id']}", {"page_settings": page, "variables": {"client.company": "Contoso Ltd"}, "base_revision": d["revision"], "checkpoint": False})
    t0 = time.time()
    r = call("GET", f"/documents/{doc['id']}/export.pdf", raw=True)
    ms = int((time.time() - t0) * 1000)
    pdf = r.read(); renderer = r.headers.get("x-wigmore-renderer")
    f = OUT / "complex-proposal.pdf"; f.write_bytes(pdf)
    info = subprocess.run(["pdfinfo", "-f", "1", "-l", "999", str(f)], capture_output=True, text=True).stdout
    pages = int(re.search(r"Pages:\s+(\d+)", info).group(1))
    sizes = re.findall(r"Page\s+\d+ size:\s+([\d.]+) x ([\d.]+)", info)
    fonts = subprocess.run(["pdffonts", str(f)], capture_output=True, text=True).stdout.splitlines()[2:]
    embedded = [l for l in fonts if l.split() and " yes " in l]
    texts = [subprocess.run(["pdftotext", "-f", str(i), "-l", str(i), "-layout", str(f), "-"], capture_output=True, text=True).stdout for i in range(1, pages + 1)]
    imgs = subprocess.run(["pdfimages", "-list", str(f)], capture_output=True, text=True).stdout.splitlines()[2:]
    subprocess.run(["pdftoppm", "-r", "60", "-png", str(f), str(OUT / "complex-proposal-page")], check=True)
    table_pages = [i + 1 for i, x in enumerate(texts) if "Deliverable " in x]
    checks = {
        "renderer_is_gotenberg": renderer == "gotenberg",
        "multi_page": pages >= 5,
        "landscape_page_present": any(float(w) > float(hh) for w, hh in sizes),
        "portrait_pages_present": any(float(w) < float(hh) for w, hh in sizes),
        "all_fonts_embedded": len(fonts) > 0 and len(embedded) == len([l for l in fonts if l.strip()]),
        "image_embedded": len(imgs) >= 1,
        "cover_has_no_header": "Wigmore Doc · Digital Workplace Proposal" not in texts[0],
        "header_on_later_pages": all("Digital Workplace Proposal" in x for x in texts[1:]),
        "page_numbers_on_later_pages": all(re.search(rf"Page {i + 1} of {pages}", texts[i]) for i in range(1, pages)),
        "table_spans_pages": len(table_pages) >= 2,
        "table_header_repeated": all(re.search(r"Phase\s+Deliverable\s+Owner\s+Week", texts[i - 1]) for i in table_pages),
        "merge_field_substituted": "Contoso Ltd" in texts[0],
        "pricing_rendered": "€6,918.75" in "".join(texts),
        "fields_rendered": "Purchase order number" in "".join(texts) and "(initials)" in "".join(texts),
        "watermark_on_every_page": all("DRAFT" in subprocess.run(["pdftotext", "-raw", "-f", str(i), "-l", str(i), str(f), "-"], capture_output=True, text=True).stdout for i in range(1, pages + 1)),
    }
    report = {"document_id": doc["id"], "renderer": renderer, "render_ms": ms, "bytes": len(pdf), "pages": pages, "page_sizes_pt": sizes,
              "fonts": [l.split()[0] for l in fonts if l.split()], "embedded_fonts": len(embedded), "images": len(imgs), "table_pages": table_pages, "checks": checks,
              "passed": all(checks.values()), "at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    (OUT / "pdf-pipeline-report.json").write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))
    sys.exit(0 if report["passed"] else 1)

if __name__ == "__main__":
    main()
