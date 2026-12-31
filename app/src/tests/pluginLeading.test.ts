import { describe, expect, it } from "vitest";

import { ledTo } from "../plugins/kept/leading";

describe("ledTo", () => {
  it("leads to a document, with or without a heading of it", () => {
    for (const to of ["tisty:doc/dev_a-1", "tisty:doc/dev_a-1#Plan"])
      expect(ledTo(to)).toEqual({ kind: "doc", id: "dev_a-1" });
  });

  it("leads to a task", () => {
    expect(ledTo("tisty:task/01J")).toEqual({ kind: "task", id: "01J" });
  });

  it("leads out to a web, a mail or a document's own address", () => {
    for (const href of [
      "http://a.example",
      "HTTPS://a.example/x?q=1",
      "mailto:ana@example.com",
      "tisty://doc?id=dev_a-1",
    ])
      expect(ledTo(href)).toEqual({ kind: "web", href });
  });

  it("leads to what the document keeps attached", () => {
    expect(ledTo("files/ticket.pdf")).toEqual({ kind: "file", id: "files/ticket.pdf" });
  });

  it("leads nowhere the page would not", () => {
    for (const to of [
      "",
      "javascript:alert(1)",
      "data:text/html,x",
      "file:///etc/passwd",
      "C:\\x",
      "tisty:design/x",
      "tisty:doc/",
      "tisty:task/",
      "https://",
      "tisty://task?id=t1",
      "#x",
      "/etc/passwd",
      "\\\\server\\share\\x",
    ])
      expect(ledTo(to), to).toBeUndefined();
  });
});
