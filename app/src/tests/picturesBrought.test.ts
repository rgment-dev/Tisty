import { beforeEach, describe, expect, it, vi } from "vitest";

const served = vi.hoisted(() => vi.fn());

vi.mock("../core", async (real) => ({ ...(await real<typeof import("../core")>()), served }));

const { picturesBrought } = await import("../plugins/running/picturesBrought");

const run = vi.fn();
const when = vi.fn();
const preview = () =>
  picturesBrought(
    { "links.getPreview": { run } } as unknown as Parameters<typeof picturesBrought>[0],
    { when },
  )["links.getPreview"].run;
const asked = (run: ReturnType<typeof preview>, id: string) =>
  run({ id }, ...([] as unknown as [AbortSignal]));

beforeEach(() => {
  vi.resetAllMocks();
  served.mockResolvedValue("asset://here");
  when.mockResolvedValue(7);
});

describe("a picture only the cloud holds, asked for by a plugin", () => {
  it("comes down when the person has just pressed, and the call is made again", async () => {
    run.mockResolvedValueOnce(null).mockResolvedValueOnce("pixels");

    expect(await asked(preview(), "attachments/a-1a2b3c4d.png")).toBe("pixels");

    expect(served).toHaveBeenCalledOnce();
    expect(served).toHaveBeenCalledWith("attachments/a-1a2b3c4d.png");
    expect(run).toHaveBeenCalledTimes(2);
  });

  it("brings one for each press", async () => {
    run.mockResolvedValue(null);
    const ask = preview();

    await asked(ask, "attachments/b-1a2b3c4d.png");
    await asked(ask, "attachments/c-1a2b3c4d.png");
    expect(served).toHaveBeenCalledOnce();

    when.mockResolvedValue(9);
    await asked(ask, "attachments/c-1a2b3c4d.png");
    expect(served).toHaveBeenCalledTimes(2);
  });

  it.each([
    ["nobody pressed", "attachments/d-1a2b3c4d.png", undefined],
    ["it is no picture", "attachments/e-1a2b3c4d.pdf", 7],
  ])("asks for nothing more when %s", async (_, id, pressed) => {
    when.mockResolvedValue(pressed);
    run.mockResolvedValue(null);

    expect(await asked(preview(), id)).toBeNull();

    expect(served).not.toHaveBeenCalled();
    expect(run).toHaveBeenCalledOnce();
  });

  it("stays unseen when it cannot be brought", async () => {
    served.mockRejectedValue("cloudWithout");
    run.mockResolvedValue(null);

    expect(await asked(preview(), "attachments/f-1a2b3c4d.png")).toBeNull();

    expect(served).toHaveBeenCalledOnce();
    expect(run).toHaveBeenCalledOnce();
  });

  it("asks for nothing when there is already an answer", async () => {
    run.mockResolvedValue("pixels");

    expect(await asked(preview(), "attachments/g-1a2b3c4d.png")).toBe("pixels");

    expect(served).not.toHaveBeenCalled();
    expect(run).toHaveBeenCalledOnce();
  });
});
