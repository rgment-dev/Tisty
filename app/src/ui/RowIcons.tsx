interface Drawn {
  className?: string;
}

function Stroke({ d, className = "size-3" }: Drawn & { d: string }) {
  return (
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.7}
      strokeLinecap="round"
      strokeLinejoin="round"
      className={`shrink-0 ${className}`}
    >
      <path d={d} />
    </svg>
  );
}

export const Tick = ({ className }: Drawn) => <Stroke d="m3.5 8.5 3 3 6-7" className={className} />;

export const Cross = ({ className }: Drawn) => (
  <Stroke d="m4 4 8 8m0-8-8 8" className={className} />
);

export const Away = ({ className }: Drawn) => (
  <Stroke d="M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0M5.5 8h5" className={className} />
);

export const Back = ({ className }: Drawn) => (
  <Stroke d="M14 8A6 6 0 1 1 2 8a6 6 0 0 1 12 0M5.5 8h5M8 5.5v5" className={className} />
);

/** Points right while what it folds is shut, and down while it is open. */
export const Chevron = ({ open, className = "" }: Drawn & { open: boolean }) => (
  <Stroke d="m6 3.5 4.5 4.5L6 12.5" className={`size-3 ${open ? "rotate-90" : ""} ${className}`} />
);

/** The agents' mark: an outline while they work, full and teal once it waits on the person. */
export const Diamond = ({ full, className = "size-4" }: Drawn & { full?: boolean }) => (
  <svg
    viewBox="0 0 16 16"
    aria-hidden="true"
    data-diamond={full ? "full" : "open"}
    fill={full ? "currentColor" : "none"}
    stroke="currentColor"
    strokeWidth={1.4}
    strokeLinejoin="round"
    className={`shrink-0 ${full ? "text-hue-teal" : "text-faint"} ${className}`}
  >
    <path d="M8 2.6 13.4 8 8 13.4 2.6 8z" />
  </svg>
);
