import { describe, it, expect } from "vitest";
import { computeBreaks } from "@/components/editor/pagination";

const o = { pageHeight: 1123, margin: 76, gap: 24 };
const content = 1123 - 2 * 76; // 971 px of content per page
const flow = (heights: number[], forceAfter: number[] = []) => { let y = 0; return heights.map((h, i) => { const b = { pos: i * 10, top: y, height: h, forceBreakAfter: forceAfter.includes(i) }; y += h; return b; }); };

describe("pagination layout", () => {
  it("keeps everything on one page when it fits", () => { expect(computeBreaks(flow([300, 300, 300]), o)).toEqual([]); });
  it("moves the first overflowing block to the next page and fills the remainder", () => {
    const br = computeBreaks(flow([400, 400, 400]), o);
    expect(br).toHaveLength(1); expect(br[0].pos).toBe(20); expect(br[0].page).toBe(1);
    expect(br[0].height).toBe((content - 800) + 2 * 76 + 24);
  });
  it("paginates long documents into the right number of pages", () => {
    const br = computeBreaks(flow(Array(60).fill(50)), o); // 3000 px of 50 px paragraphs, 19 per page
    expect(br.length + 1).toBe(Math.ceil(60 / Math.floor(content / 50)));
  });
  it("honours manual page breaks", () => {
    const br = computeBreaks(flow([100, 10, 100], [1]), o);
    expect(br).toHaveLength(1); expect(br[0].pos).toBe(20); expect(br[0].height).toBe(content - 110 + 2 * 76 + 24);
  });
  it("never inserts a break before the first block of a page (a block taller than a page overflows)", () => {
    const br = computeBreaks(flow([1500, 100]), o);
    expect(br).toHaveLength(1); expect(br[0].pos).toBe(10);
  });
});
