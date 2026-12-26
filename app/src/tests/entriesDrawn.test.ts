import { beforeEach, describe, expect, it, vi } from "vitest";

const blockPictures = vi.hoisted(() => vi.fn());
const lentIn = vi.hoisted(() => vi.fn());
const pixelsAt = vi.hoisted(() => vi.fn());

vi.mock("../plugins/pictures", async (real) => ({
  ...(await real<typeof import("../plugins/pictures")>()),
  blockPictures,
}));
vi.mock("../plugins/lending", async (real) => ({
  ...(await real<typeof import("../plugins/lending")>()),
  lentIn,
}));
vi.mock("../plugins/pictured", async (real) => ({
  ...(await real<typeof import("../plugins/pictured")>()),
  pixelsAt,
}));

const { entriesDrawn } = await import("../plugins/entriesDrawn");
const { pictureKey } = await import("../plugins/pictures");

const DRAWER = {
  id: "diagrams",
  granted: ["ui.blocks"],
  contributes: { blocks: [{ language: "mermaid", title: "Diagram", picture: "picture.html" }] },
};
const FENCE =
  '<figure class="diagram" data-at="0-9"><pre><code class="language-mermaid">graph TD</code></pre></figure>';
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>';

const drawn = async (...html: string[]) => {
  const items = html.map((one, nth) => ({ entry: String(nth), html: one }));
  return entriesDrawn({ items, next: "4" }, "pc-1");
};
const only = async (html: string) => (await drawn(html)).items[0].html;

beforeEach(() => {
  vi.clearAllMocks();
  lentIn.mockResolvedValue(() => []);
  blockPictures.mockResolvedValue(new Map());
  pixelsAt.mockResolvedValue(null);
});

describe("what Rust drew, finished by the window", () => {
  it("keeps each entry with its own words and says what is left", async () => {
    const said = await drawn("<p>One</p>", "<p>Two</p>");
    expect(said).toEqual({
      items: [
        { entry: "0", html: "<p>One</p>" },
        { entry: "1", html: "<p>Two</p>" },
      ],
      next: "4",
    });
  });

  it("draws a block with the plugin the document is lent to", async () => {
    lentIn.mockResolvedValue((file: string) => (file === "pc-1" ? [DRAWER] : []));
    const key = pictureKey({ language: "mermaid", source: "graph TD" });
    blockPictures.mockResolvedValue(new Map([[key, { svg: SVG, title: "Diagram" }]]));
    const html = await only(FENCE);
    expect(html).toContain('<img src="data:image/svg+xml');
    expect(html).not.toContain("graph TD");
  });

  it("leaves a block as its code with nobody to draw it, or one that cannot", async () => {
    expect(await only(FENCE)).toContain("graph TD");
    expect(blockPictures).not.toHaveBeenCalled();
    lentIn.mockResolvedValue(() => [DRAWER]);
    expect(await only(FENCE)).toContain("graph TD");
    expect(blockPictures).toHaveBeenCalledOnce();
  });

  it("leaves the plugins what is left of its while, and no more", async () => {
    vi.useFakeTimers();
    try {
      lentIn.mockResolvedValue(() => [DRAWER]);
      pixelsAt.mockReturnValue(new Promise(() => undefined));
      const files = Array.from(
        { length: 12 },
        (_, n) => `<img src="data:image/avif;base64,A${n}" alt="p${n}">`,
      );
      const html = only(files.join("") + FENCE);
      await vi.advanceTimersByTimeAsync(10_000);
      expect(await html).toContain("<span>p11</span>");
      expect(pixelsAt).toHaveBeenCalledOnce();
      expect(blockPictures).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it("draws a file written twice only once", async () => {
    pixelsAt.mockResolvedValue({ made: "data:image/png;base64,BBBB", wide: 218 });
    const image = '<img src="data:image/svg+xml;base64,AAAA" alt="A map">';
    await only(image + image);
    expect(pixelsAt).toHaveBeenCalledOnce();
  });

  it("gives the pixels of a file Rust cannot draw, and its words when there are none", async () => {
    const image = '<img src="data:image/svg+xml;base64,AAAA" alt="A map">';
    pixelsAt.mockResolvedValueOnce({ made: "data:image/png;base64,BBBB", wide: 218 });
    expect(await only(image)).toBe(
      '<img src="data:image/png;base64,BBBB" alt="A map" width="218">',
    );
    expect(await only(image)).toBe("<span>A map</span>");
  });

  it("adds no more than what fits in the answer", async () => {
    pixelsAt.mockResolvedValue({
      made: `data:image/png;base64,${"B".repeat(4_500_000)}`,
      wide: 4_000,
    });
    const image = '<img src="data:image/avif;base64,AAAA" alt="big">';
    const html = await only(image + image);
    expect(html.length).toBeLessThan(5_000_000);
    expect(html).toContain("<span>big</span>");
  });

  it("lets out nothing that leads away, runs or names a place of the page", async () => {
    const html = await only(
      '<p id="x" data-at="0-4" onclick="go()"><a href="https://a.org">a</a><img src="https://b.org/b.png" alt="b"><b style="background:url(https://c.org)">c</b></p><script>1</script><iframe src="https://d.org"></iframe>',
    );
    expect(html).toBe('<p><a>a</a><img alt="b"><b>c</b></p>');
  });

  it("makes each link one a key can reach", async () => {
    expect(await only('<a data-link="4">a</a>')).toBe(
      '<a data-link="4" role="link" tabindex="0">a</a>',
    );
  });

  it("says what a callout is and colours its code", async () => {
    const html = await only(
      '<blockquote class="callout" data-callout="tip"><p>x</p></blockquote><figure class="code"><pre><code class="language-js">const a = 1;</code></pre></figure>',
    );
    expect(html).toMatch(/data-said="[^"]+"/);
    expect(html).toContain("hljs-keyword");
  });
});
