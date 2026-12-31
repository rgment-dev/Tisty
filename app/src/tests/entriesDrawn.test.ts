import { beforeEach, describe, expect, it, vi } from "vitest";

const blockPictures = vi.hoisted(() => vi.fn());
const lentIn = vi.hoisted(() => vi.fn());
const invoked = vi.hoisted(() => vi.fn());
const playable = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke: invoked }));
vi.mock("../plugins/calls/files/playable", () => ({ playable }));
vi.mock("../plugins/running/pictures", async (real) => ({
  ...(await real<typeof import("../plugins/running/pictures")>()),
  blockPictures,
}));
vi.mock("../plugins/calls/blocks/lending", async (real) => ({
  ...(await real<typeof import("../plugins/calls/blocks/lending")>()),
  lentIn,
}));

const { entriesDrawn, textDrawn } = await import("../plugins/entriesDrawn");
const { pictureKey } = await import("../plugins/kept/picture");

const DRAWER = {
  id: "diagrams",
  granted: ["ui.blocks"],
  contributes: { blocks: [{ language: "mermaid", title: "Diagram", picture: "picture.html" }] },
};
const FENCE =
  '<figure class="diagram" data-at="0-9"><pre><code class="language-mermaid">graph TD</code></pre></figure>';
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>';
const FROM = "/@media/diary/Zk3_uQ-9xPbT0aVwLr7HdNcE1sYgMfJi";

const PLAYER = FROM.replace("/@media/diary/", "/diary/@player/");

const lent: Record<string, unknown> = {};
const asked = () => invoked.mock.calls.filter(([cmd]) => cmd === "plugin_media");

const drawn = async (...html: string[]) => {
  const items = html.map((one, nth) => ({ entry: String(nth), html: one }));
  return entriesDrawn({ items, next: "4" }, "pc-1", "diary");
};
const only = async (html: string) => (await drawn(html)).items[0].html;
const boxed = async (html: string) => {
  const box = document.createElement("div");
  box.innerHTML = await only(html);
  return box;
};

const file = (to: string, words: string, more = 'data-file=""') =>
  `<a data-link="4" data-to="${to}" ${more}>${words}</a>`;
const alone = (inside: string) => `<section data-entry="0.0"><p>${inside}</p></section>`;

beforeEach(() => {
  vi.clearAllMocks();
  for (const key of Object.keys(lent)) delete lent[key];
  lentIn.mockResolvedValue(() => []);
  blockPictures.mockResolvedValue(new Map());
  invoked.mockImplementation((cmd: string, args: { names?: string[] }) => {
    if (cmd === "plugin_media")
      return Promise.resolve(args.names?.map((name) => lent[name] ?? null));
    if (cmd === "weighs") return Promise.resolve(2048);
    return Promise.resolve(null);
  });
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

  it("keeps the print the next minor gives, and adds none of its own", async () => {
    const said = { items: [], next: null, print: "p1" };

    expect(await entriesDrawn(said, "pc-1", "diary")).toEqual(said);
    expect(await entriesDrawn({ items: [], next: null }, "pc-1", "diary")).not.toHaveProperty(
      "print",
    );
  });

  it("draws a block with the plugin the document is lent to", async () => {
    lentIn.mockResolvedValue((id: string) => (id === "pc-1" ? [DRAWER] : []));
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
      invoked.mockReturnValue(new Promise(() => undefined));
      const html = only(alone(file("attachments/a-1a2b3c4d.png", "p")) + FENCE);
      await vi.advanceTimersByTimeAsync(10_000);
      expect(await html).toContain("graph TD");
      expect(blockPictures).not.toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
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

  it("gives a link to a document a ticket in place of where it goes", async () => {
    const cited = '<p><a data-link="4" data-to="tisty:doc/dev_a-0002">Trips</a></p>';
    const first = (await boxed(cited)).querySelector("a") as HTMLAnchorElement;
    expect(first.getAttribute("data-glance")).toBeTruthy();
    expect(first.hasAttribute("data-to")).toBe(false);
    expect(first.outerHTML).not.toContain("dev_a-0002");
    const again = (await boxed(cited)).querySelector("a");
    expect(again?.getAttribute("data-glance")).toBe(first.getAttribute("data-glance"));
  });

  it("gives a cited document a ticket too, whether alone or in a sentence", async () => {
    for (const html of [
      alone(file("tisty:doc/dev_a-0002", "Trips")),
      alone(`See ${file("tisty:doc/dev_a-0002", "Trips")} today`),
    ]) {
      const box = await boxed(html);
      expect(box.querySelector("a")?.getAttribute("data-glance")).toBeTruthy();
      expect(box.innerHTML).not.toContain("dev_a-0002");
    }
  });

  it("gives no ticket to a link to the web or to a task, and lets through none written", async () => {
    const html = await only(
      '<p data-glance="a"><a data-link="1">web</a><a data-link="2" data-to="tisty:task/01A">task</a>' +
        '<a data-link="3" data-glance="written">one</a><span data-glance="b">two</span></p>',
    );
    expect(html).not.toContain("data-glance");
  });

  it("says what a callout is and colours its code", async () => {
    const html = await only(
      '<blockquote class="callout" data-callout="tip"><p>x</p></blockquote><figure class="code"><pre><code class="language-js">const a = 1;</code></pre></figure>',
    );
    expect(html).toMatch(/data-said="[^"]+"/);
    expect(html).toContain("hljs-keyword");
  });
});

describe("the pictures, sounds and films of a document", () => {
  const PHOTO = "attachments/lake-1a2b3c4d.jpg";

  it("shows a photo from the address of its plugin, with its measures and its words", async () => {
    lent[PHOTO] = { src: FROM, wide: 30, tall: 40 };
    const box = await boxed(alone(file(PHOTO, "The lake")));
    const image = box.querySelector("img") as HTMLImageElement;
    expect(Object.fromEntries([...image.attributes].map((one) => [one.name, one.value]))).toEqual({
      src: FROM,
      alt: "The lake",
      loading: "lazy",
      decoding: "async",
      width: "30",
      height: "40",
    });
    expect(asked()).toEqual([["plugin_media", { plugin: "diary", names: [PHOTO] }]]);
    expect(box.innerHTML).not.toMatch(/data-to|data-file|lake-1a2b|href/);
  });

  it("shows a photo inside a link, one with no words of its own and one not measured", async () => {
    lent[PHOTO] = { src: FROM, wide: null, tall: null };
    const linked = await boxed(
      `<p><a data-link="0"><span data-to="${PHOTO}" data-file="">Map</span></a></p>`,
    );
    expect(linked.querySelector("a > img")?.getAttribute("src")).toBe(FROM);
    expect(linked.querySelector("img")?.hasAttribute("width")).toBe(false);
    const bare = await boxed(alone(file(PHOTO, "lake-1a2b3c4d.jpg")));
    expect(bare.querySelector("img")?.getAttribute("alt")).toBe("");
    expect(bare.innerHTML).not.toContain("lake-1a2b");
  });

  it("keeps a photo this computer does not hold as a card that opens it", async () => {
    const box = await boxed(alone(file(PHOTO, "The lake")));
    const card = box.querySelector("a.doc-card.is-file") as HTMLElement;
    expect(card.getAttribute("data-link")).toBe("4");
    expect(card.textContent).toContain("The lake");
    expect(box.querySelector("img")).toBeNull();
    expect(box.innerHTML).not.toMatch(/data-to|data-file|lake-1a2b|href/);
  });

  it("keeps one written as a file as a card, alone or inside a sentence", async () => {
    lent[PHOTO] = { src: FROM, wide: 30, tall: 40 };
    const card = await boxed(alone(file(PHOTO, "Plan", 'data-file="card"')));
    const its = card.querySelector("a.doc-card.is-file") as HTMLElement;
    expect(its.textContent).toContain("2.0 kB");
    expect(card.querySelector("img")).toBeNull();
    const inside = await boxed(`<p>See ${file(PHOTO, "Plan", 'data-file="card"')} now</p>`);
    expect(inside.querySelector("a.card")?.getAttribute("data-link")).toBe("4");
  });

  it.each([
    ["audio", "attachments/song-1a2b3c4d.mp3"],
    ["video", "attachments/walk-1a2b3c4d.mp4"],
  ])("plays %s from the address of its plugin", async (as, at) => {
    lent[at] = { src: FROM, wide: null, tall: null };
    const box = await boxed(alone(file(at, "Mine")));
    const player = box.querySelector(as) as HTMLElement;
    expect(player.getAttribute("src")).toBe(FROM);
    expect(player.hasAttribute("controls")).toBe(true);
    delete lent[at];
    const away = await boxed(alone(file(at, "Mine")));
    expect(away.querySelector(as)).toBeNull();
    expect(away.querySelector("a.doc-card.is-file")).not.toBeNull();
  });

  it.each([
    ["audio", "attachments/song-1a2b3c4d.mp3", "border:0"],
    [
      "video",
      "attachments/walk-1a2b3c4d.mp4",
      "border:0;aspect-ratio:1080/1920;width:min(1080px,calc(28rem*1080/1920));max-width:100%;height:auto",
    ],
  ])("plays %s in a frame where players come in one", async (as, at, sized) => {
    playable.mockResolvedValue([1080, 1920]);
    lent[at] = { src: PLAYER, framed: true, wide: null, tall: null };
    const box = await boxed(alone(file(at, "Mine")));
    const player = box.querySelector(`.media.is-${as} > iframe.media-player`) as HTMLElement;
    expect(player.getAttribute("src")).toBe(PLAYER);
    expect(player.getAttribute("title")).toBe("Mine");
    expect(player.getAttribute("style")).toBe(sized);
    expect(box.querySelector("audio, video")).toBeNull();
    expect(box.innerHTML).not.toContain("1a2b3c4d");
  });

  it.each(["attachments/walk-1a2b3c4d.ogv", "attachments/song-1a2b3c4d.ogg"])(
    "keeps %s as a card when the window cannot play it",
    async (at) => {
      playable.mockResolvedValue(null);
      lent[at] = { src: PLAYER, framed: true, wide: null, tall: null };
      const box = await boxed(alone(file(at, "Mine")));
      expect(box.querySelector("iframe")).toBeNull();
      expect(box.querySelector("a.doc-card.is-file")?.getAttribute("data-link")).toBe("4");
    },
  );

  it("lets through no frame of the document itself nor one that leads elsewhere", async () => {
    expect(await only(`<iframe src="${PLAYER}"></iframe><p>x</p>`)).toBe("<p>x</p>");
    const at = "attachments/song-1a2b3c4d.mp3";
    const others = PLAYER.replace(/^\/[^/]+/, "/another");
    for (const src of ["https://b.org/a", FROM, others, "/diary/@player/../index.html"]) {
      lent[at] = { src, framed: true, wide: null, tall: null };
      expect((await boxed(alone(file(at, "Mine")))).querySelector("iframe")).toBeNull();
    }
  });

  it.each([
    ["a script", "<script>go()</script>"],
    ["a script of the plugin", '<script src="/diary/sheet.js"></script>'],
    ["a script in a picture", "<svg><script>go()</script></svg>"],
    ["a photo that fails", '<img src="/none" onerror="go()">'],
    ["a picture that loads", '<svg onload="go()"></svg>'],
    ["a list that opens", '<details open ontoggle="go()">x</details>'],
    ["an animation that begins", '<svg><animate onbegin="go()" attributeName="x"></animate></svg>'],
    ["a style and its animation", '<style>b{}</style><b onanimationstart="go()">x</b>'],
    ["a frame of code", '<iframe src="javascript:go()"></iframe>'],
    ["a frame with its page", '<iframe srcdoc="<script>go()</script>"></iframe>'],
    ["a player with its page", `<iframe src="${PLAYER}" srcdoc="<p>x</p>"></iframe>`],
    ["an object", '<object data="data:text/html,x"></object>'],
    ["an embed", '<embed src="data:text/html,x">'],
    ["a link of code", '<a href="javascript:go()">x</a>'],
    ["a link in a picture", '<svg><a xlink:href="javascript:go()"><path></path></a></svg>'],
    ["a link in a formula", '<math><mi href="javascript:go()">x</mi></math>'],
    ["a link to another page", '<a target="_top" href="/away">x</a>'],
    ["a form", '<form action="javascript:go()"><button formaction="/away">x</button></form>'],
    ["a page that moves on", '<meta http-equiv="refresh" content="0;url=/away">'],
    ["another base", '<base href="https://b.org/">'],
    ["a photo from outside", '<img src="https://b.org/a.png" srcset="https://b.org/b.png 2x">'],
    ["a background from outside", '<b style="background:url(https://b.org/a.png)">x</b>'],
    [
      "a background of several sizes",
      "<b style=\"background:image-set('https://b.org/a.png' 1x)\">x</b>",
    ],
    ["a background with escapes", '<b style="background:u\\72l(https://b.org/a.png)">x</b>'],
    ["a link that is set", '<svg><a><set attributeName="href" to="/away"></set></a></svg>'],
    [
      "a link that is animated",
      '<svg><a><animate attributeName="href" values="/away"></animate></a></svg>',
    ],
    [
      "a picture that turns",
      '<svg><g><animateTransform attributeName="transform" to="go()"></animateTransform></g></svg>',
    ],
    [
      "a picture that moves",
      '<svg><g><animateMotion path="go()"><mpath href="/away"></mpath></animateMotion></g></svg>',
    ],
  ])("lets out nothing of %s, and brings the player beside it", async (_, hostile) => {
    playable.mockResolvedValue([1080, 1920]);
    const at = "attachments/song-1a2b3c4d.mp3";
    lent[at] = { src: PLAYER, framed: true, wide: null, tall: null };
    const box = await boxed(hostile + alone(file(at, "Mine")));
    const frames = [...box.querySelectorAll("iframe")];
    expect(frames.map((one) => one.getAttribute("src"))).toEqual([PLAYER]);
    expect(frames[0].closest(".media.is-audio")).not.toBeNull();
    expect(box.querySelector("script, style, meta, base, object, embed, form, button")).toBeNull();
    const said = [...box.querySelectorAll("*")].flatMap((one) => one.getAttributeNames());
    expect(said.filter((name) => /^on|href$|^src(?:doc|set)$|action$/.test(name))).toEqual([]);
    expect(box.innerHTML).not.toMatch(/go\(\)|b\.org|\/away/);
  });

  it("keeps the styles and the pictures it draws itself", async () => {
    const table =
      '<table><colgroup><col style="width:120px"></colgroup><tbody><tr><td style="text-align:right">1</td></tr></tbody></table>';
    expect(await only(table)).toBe(table);
    const formula =
      '<math><mtd style="padding-left:0.5em;color:rgb(1, 2, 3)"><mi>x</mi></mtd></math>';
    expect(await only(formula)).toBe(formula);
    const code =
      '<figure class="code"><pre><code class="language-js">const a = 1;</code></pre></figure>';
    expect(await only(code)).toContain('<span class="hljs-keyword">const</span>');
    lentIn.mockResolvedValue(() => [DRAWER]);
    const key = pictureKey({ language: "mermaid", source: "graph TD" });
    const moving = SVG.replace("></svg>", '><style>a{b:url("#c")}</style><animate/></svg>');
    blockPictures.mockResolvedValue(new Map([[key, { svg: moving, title: "Diagram" }]]));
    const image = (await boxed(FENCE)).querySelector("img");
    const drawing = decodeURIComponent(image?.getAttribute("src") ?? "");
    expect(drawing).toBe(`data:image/svg+xml;charset=utf-8,${moving}`);
  });

  it("lets no player or source of the document itself through", async () => {
    const html = await only(
      `<audio src="${FROM}" controls></audio><video src="https://b.org/a.mp4"></video><p>x</p>`,
    );
    expect(html).toBe("<p>x</p>");
  });

  it("takes no address that leads elsewhere, and keeps a card when none comes", async () => {
    lent[PHOTO] = { src: "https://b.org/a.jpg", wide: 1, tall: 1 };
    expect((await boxed(alone(file(PHOTO, "a")))).querySelector("img[src]")).toBeNull();
    invoked.mockRejectedValue(new Error("gone"));
    const box = await boxed(alone(file(PHOTO, "a")));
    expect(box.querySelector("a.doc-card.is-file")).not.toBeNull();
  });

  it("leaves a link to a site a link and asks the internet for nothing", async () => {
    expect(await only(alone('<a data-link="4">https://a.org</a>'))).toContain(
      '<p><a data-link="4" role="link" tabindex="0">https://a.org</a></p>',
    );
    expect(invoked.mock.calls.map(([cmd]) => cmd)).not.toContain("glimpse_fetch");
    expect(asked()).toEqual([]);
  });

  it("draws the card of a widget that opens by the byte of its fence", async () => {
    const box = await boxed(
      '<figure class="code" data-widget="9"><figcaption>Clock</figcaption><pre><code class="language-widget">{}</code></pre></figure>',
    );
    const card = box.querySelector("a.doc-card.is-file") as HTMLElement;
    expect(card.getAttribute("data-link")).toBe("9");
    expect(card.textContent).toContain("Clock");
    expect(box.innerHTML).not.toContain("data-widget");
  });

  it("draws the same entry the same each time, with its photo and its pinned note", async () => {
    lent[PHOTO] = { src: FROM, wide: 30, tall: 40 };
    const notes = Array.from(
      { length: 40 },
      (_, n) => `<blockquote class="callout" data-callout="idea"><p>Note ${n}</p></blockquote>`,
    ).join("");
    const html = alone(file(PHOTO, "The lake")) + notes;

    const first = await only(html);

    expect(await only(html)).toBe(first);
    const box = document.createElement("div");
    box.innerHTML = first;
    for (const note of box.querySelectorAll('blockquote[data-callout="idea"]')) {
      expect(note.getAttribute("data-hold")).toBeTruthy();
      expect(note.getAttribute("data-pin")).toMatch(/^[0-3]$/);
      expect(note.getAttribute("style")).toContain("--tilt");
    }
    const pins = [...box.querySelectorAll("svg.sticky-pin")];
    expect(pins.length).toBeGreaterThan(0);
    const ids = pins.flatMap((pin) => [...pin.querySelectorAll("[id]")].map((one) => one.id));
    expect(new Set(ids).size).toBe(ids.length);
    for (const [, id] of first.matchAll(/url\(#([^)]+)\)/g)) expect(ids).toContain(id);
    const two = await drawn(notes, notes);
    const all = two.items.flatMap((one) =>
      [...one.html.matchAll(/ id="([^"]+)"/g)].map(([, id]) => id),
    );
    expect(all.length).toBe(ids.length * 2);
    expect(new Set(all).size).toBe(all.length);
  });
});

describe("a text of the plugin's own, finished by the window", () => {
  const own = async (html: string, text = "x") => (await textDrawn({ html }, text, "talker")).html;

  it("looks for nothing its words name and says only the words", async () => {
    lent["attachments/a-1a2b3c4d.png"] = { src: FROM, wide: 40, tall: 30, framed: false };
    const html = await own(
      [
        alone(file("attachments/a-1a2b3c4d.png", "a photo")),
        alone(file("attachments/b-1a2b3c4d.pdf", "a bill", 'data-file="card"')),
        alone(file("attachments/c-1a2b3c4d.mp3", "a song")),
        '<p><a data-link="9" data-to="tisty:doc/dev_a-0002">Trips</a></p>',
      ].join(""),
    );
    expect(invoked).not.toHaveBeenCalled();
    expect(playable).not.toHaveBeenCalled();
    for (const one of ["attachments", "src=", "data-to", "data-glance", "dev_a-0002", "width"])
      expect(html).not.toContain(one);
    for (const one of ["a photo", "a bill", "a song", "Trips"]) expect(html).toContain(one);
  });

  it("draws the same whether what it names is there or not", async () => {
    const said = alone(file("attachments/a-1a2b3c4d.png", "a photo"));
    const without = await own(said);
    lent["attachments/a-1a2b3c4d.png"] = { src: FROM, wide: 40, tall: 30, framed: false };
    expect(await own(said)).toBe(without);
  });

  it("leaves a widget as its code and offers nothing to open it", async () => {
    const html = await own(
      '<figure class="code" data-widget="0"><pre><code class="language-html">let a = 1</code></pre></figure>',
    );
    expect(html).toContain("let");
    expect(html).not.toMatch(/data-widget|data-link|doc-card/);
  });

  it("lets out nothing that leads away or runs", async () => {
    const html = await own(
      '<p onclick="go()"><img src="https://b.org/b.png" alt="b"><b style="background:url(https://c.org)">c</b></p><iframe src="/talker/@player/a"></iframe><script>1</script>',
    );
    expect(html).toBe('<p><img alt="b"><b>c</b></p>');
  });

  it("asks nobody whom its blocks go to: only the one of the diagrams draws them", async () => {
    await own(FENCE);
    expect(lentIn).not.toHaveBeenCalled();
    expect(invoked).not.toHaveBeenCalled();
  });
});
