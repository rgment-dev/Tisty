// block.changed
onAsked("block.changed", ({ source }) => draw(source));

// block.decided
onAsked("block.decided", ({ answer, source }) => {
  if (answer === "done") draw(source);
});

// block.draw
onAsked("block.draw", ({ source, width, dark }) => ({
  svg: pictureOf(source, { width, dark }),
}));

// capture.keep
onAsked("capture.keep", async ({ text }) => {
  await call("docs.addEntry", { kind: "ideas", title: "Ideas", text });
});

// card.changed
onAsked("card.changed", ({ doc }) => drawCard(doc));

// clock.rang
onAsked("clock.rang", ({ alarm }) => {
  if (alarm === "water") refresh();
});

// command.run
onCommands({
  count: async ({ doc }) => {
    if (doc) await countWords(doc);
  },
});

// events.changed
onAsked("events.changed", ({ kind }) => {
  if (kind === "tasks") refresh();
});

// folder.changed
onAsked("folder.changed", ({ open }) => {
  if (open === "new-skill") draw(open);
  else refresh();
});

// live.changed
onAsked("live.changed", ({ kind }) => {
  if (kind !== "over") refresh();
});

// look.changed
onAsked("look.changed", ({ dark }) => drawCanvas(dark));

// mirror.shape
onAsked("mirror.shape", ({ text, into }) => ({
  items: [
    {
      key: null,
      text: into === "markdown" ? text.replace(/^\* /gm, "- ") : text.replace(/^- /gm, "* "),
      fields: {},
    },
  ],
}));

// permissions.changed
onAsked("permissions.changed", async () => {
  const { lacks } = await call("permissions.check", { method: "linked.list" });
  showFiles(lacks === null);
});

// ping
onAsked("ping", () => null);

// places.changed
onAsked("places.changed", () => refresh());

// settings.changed
onAsked("settings.changed", async () => {
  const { columns } = await call("settings.get", {});
  drawBoard(Number(columns));
});

// share.check
onAsked("share.check", async ({ share }) => {
  const { status } = await call("network.fetch", { url: `https://api.example.com/shares/${share}` });
  return { live: status === 200 };
});

// share.create
onAsked("share.create", async ({ title, text }) => {
  const { status, body } = await call("network.fetch", {
    url: "https://api.example.com/shares",
    method: "POST",
    body: JSON.stringify({ title, text }),
  });
  if (status === 413) decline("too-big");
  const { id } = JSON.parse(body.text);
  return { share: id, link: `https://share.example.com/${id}` };
});

// share.delete
onAsked("share.delete", async ({ share }) => {
  const { status } = await call("network.fetch", {
    url: `https://api.example.com/shares/${share}`,
    method: "DELETE",
  });
  if (status >= 500) decline("busy");
});

// share.renew
onAsked("share.renew", async ({ share }) => {
  const { status } = await call("network.fetch", {
    url: `https://api.example.com/shares/${share}/renew`,
    method: "POST",
  });
  if (status === 429) decline("full");
  return { link: `https://share.example.com/${share}` };
});

// sheet.changed
onAsked("sheet.changed", ({ doc, writable }) => {
  if (doc) drawSheet(doc, writable);
});

// view.changed
onAsked("view.changed", ({ near }) => {
  if (near) refresh();
});
