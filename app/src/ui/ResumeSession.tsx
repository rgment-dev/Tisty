import { useState } from "react";
import { copied } from "../core";
import { fill, t } from "../locales";

interface Props {
  /** How its agent is called. */
  agent: string;
  line: string;
  /** Its agent finds it only from the folder it was held in. */
  inItsFolder: boolean;
  onClose: () => void;
  onError?: (problem: unknown) => void;
}

export default function ResumeSession({
  agent,
  line,
  inItsFolder,
  onClose,
  onError,
}: Readonly<Props>) {
  const [done, setDone] = useState(false);
  return (
    <div className="my-1 rounded-[10px] border border-hair p-2.5 text-[12.5px]">
      <p className="text-soft">
        {fill(inItsFolder ? "referResumeThere" : "referResumeHow", agent)}
      </p>
      <code className="my-2 block rounded-md bg-hover px-2.5 py-1.5 font-mono text-[11.5px] break-all select-all">
        {line}
      </code>
      <div className="flex justify-end gap-1.5">
        <button
          type="button"
          onClick={onClose}
          className="rounded-md px-2.5 py-1 text-[11.5px] text-faint hover:bg-hover"
        >
          {t("referClose")}
        </button>
        <button
          type="button"
          onClick={() =>
            void copied(line)
              .then(() => setDone(true))
              .catch((problem) => onError?.(problem))
          }
          className="rounded-md bg-accent-soft px-2.5 py-1 text-[11.5px] text-ink"
        >
          {t(done ? "referCopied" : "referResumeCopy")}
        </button>
      </div>
    </div>
  );
}
