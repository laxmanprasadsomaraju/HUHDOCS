// DOCX import: Word tracked changes become suggestion marks, comments are extracted with their
// anchored text, header/footer text (with PAGE / NUMPAGES fields) maps to page settings.
import { describe, it, expect } from "vitest";
import { zipSync, strToU8 } from "fflate";
import { importDocx, markTrackedChanges, sentinelsToMarks } from "../lib/docx";

const W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"';
function makeDocx(): File {
  const files = {
    "[Content_Types].xml": strToU8(`<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/></Types>`),
    "_rels/.rels": strToU8(`<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>`),
    "word/_rels/document.xml.rels": strToU8(`<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="comments.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/><Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>`),
    "word/document.xml": strToU8(`<?xml version="1.0" encoding="UTF-8"?><w:document ${W}><w:body>
      <w:p><w:r><w:t xml:space="preserve">The monthly fee is </w:t></w:r><w:del w:id="1" w:author="Ann Buyer" w:date="2026-01-01T00:00:00Z"><w:r><w:delText>100</w:delText></w:r></w:del><w:ins w:id="2" w:author="Ann Buyer" w:date="2026-01-01T00:00:00Z"><w:r><w:t>120</w:t></w:r></w:ins><w:r><w:t xml:space="preserve"> EUR.</w:t></w:r></w:p>
      <w:p><w:commentRangeStart w:id="7"/><w:r><w:t>Liability is unlimited.</w:t></w:r><w:commentRangeEnd w:id="7"/><w:r><w:commentReference w:id="7"/></w:r></w:p>
      <w:sectPr><w:headerReference w:type="default" r:id="rId3"/><w:footerReference w:type="default" r:id="rId4"/></w:sectPr></w:body></w:document>`),
    "word/comments.xml": strToU8(`<?xml version="1.0" encoding="UTF-8"?><w:comments ${W}><w:comment w:id="7" w:author="Bo Legal" w:date="2026-01-01T00:00:00Z"><w:p><w:r><w:t>Cap this at 12 months &amp; fees.</w:t></w:r></w:p></w:comment></w:comments>`),
    "word/header1.xml": strToU8(`<?xml version="1.0" encoding="UTF-8"?><w:hdr ${W}><w:p><w:r><w:t>Acme Ltd · Confidential</w:t></w:r></w:p></w:hdr>`),
    "word/footer1.xml": strToU8(`<?xml version="1.0" encoding="UTF-8"?><w:ftr ${W}><w:p><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> of </w:t></w:r><w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>3</w:t></w:r></w:fldSimple></w:p></w:ftr>`),
  };
  const z = zipSync(files); return new File([z], "negotiated.docx");
}

describe("DOCX import", () => {
  it("keeps tracked changes as suggestion marks with the Word author", async () => {
    const r = await importDocx(makeDocx(), async () => "x");
    expect(r.trackedChanges).toBe(2);
    expect(r.html).toMatch(/<del data-change="deletion"[^>]*data-author="Ann Buyer"[^>]*>100<\/del>/);
    expect(r.html).toMatch(/<ins data-change="insertion"[^>]*data-author="Ann Buyer"[^>]*>120<\/ins>/);
    expect(r.html).toContain("The monthly fee is ");
  });
  it("extracts comments with their anchored text, and header/footer with page fields", async () => {
    const r = await importDocx(makeDocx(), async () => "x");
    expect(r.comments).toEqual([{ id: "7", author: "Bo Legal", text: "Cap this at 12 months & fees.", anchor: "Liability is unlimited." }]);
    expect(r.header).toBe("Acme Ltd · Confidential");
    expect(r.footer).toBe("Page {page} of {pages}");
  });
  it("sentinels never leak and authors are escaped", () => {
    const authors: string[] = [];
    const xml = markTrackedChanges('<w:ins w:author="&lt;script&gt;"><w:r><w:t>x</w:t></w:r></w:ins>', authors);
    const { html } = sentinelsToMarks(`<p>${xml.match(/<w:t>([\s\S]*?)<\/w:t>/)![1]}</p>`, authors, "t");
    expect(html).not.toMatch(/[\uE000-\uE005]/); expect(html).toContain('data-author="&lt;script&gt;"');
  });
});
