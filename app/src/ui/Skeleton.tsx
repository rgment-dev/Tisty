const WIDTHS = ["38%", "92%", "84%", "64%", "30%", "88%", "72%"];

// Grey lines in the shape of a page hold its place while it is drawn, so the wait reads as one. A short place cuts them.
export default function Skeleton({ inset = "36px 40px" }: { inset?: string }) {
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute inset-x-0 top-0 flex max-h-full flex-col gap-3.5 overflow-hidden motion-safe:animate-pulse"
      style={{ padding: inset }}
    >
      {WIDTHS.map((wide, at) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: the lines are fixed and never move
          key={at}
          className={`block h-3 shrink-0 rounded-full bg-hover ${at % 4 === 0 ? "mt-2" : ""}`}
          style={{ width: wide }}
        />
      ))}
    </div>
  );
}
