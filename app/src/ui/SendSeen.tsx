import { type RefObject, useEffect, useId, useRef, useState } from "react";
import {
  pluginSendFind,
  pluginSendPicture,
  pluginSendPiece,
  type SendItem,
  type SendPiece,
  type SendRow,
} from "../api/plugins";
import { fill, t } from "../locales";
import { mild } from "./Rows";
import { searchField } from "./searchField";
import { useSeenToEnd } from "./seenToEnd";

export interface Spot {
  readonly item: number;
  readonly line: number | null;
}

const NOTHING = {};

const LINK = "text-[11.5px] text-soft underline disabled:no-underline disabled:opacity-40";
const FIELD =
  "rounded-md border border-line bg-bg px-2 py-1 text-[12.5px] outline-none placeholder:text-faint";

const sentAs = (text: string, words: string) => {
  const sought = words.toLowerCase();
  const low = text.toLowerCase();
  // Some letters change length in lower case, and a mark would then fall beside the word.
  if (!sought || low.length !== text.length) return text;
  const parts: React.ReactNode[] = [];
  let from = 0;
  for (let at = low.indexOf(sought); at >= 0; at = low.indexOf(sought, from)) {
    parts.push(text.slice(from, at), <mark key={at}>{text.slice(at, at + sought.length)}</mark>);
    from = at + sought.length;
  }
  return [...parts, text.slice(from)];
};

function Row({ row, numbered, words }: { row: SendRow; numbered: boolean; words: string }) {
  const [bare, setBare] = useState(false);
  const veiled = row.key && !bare;
  return (
    <div data-line={row.line} className="flex gap-3">
      {numbered && (
        <span className="w-14 shrink-0 text-right text-faint select-none tabular-nums">
          {row.goesOn ? "…" : row.line}
        </span>
      )}
      {veiled ? (
        <span className="text-hue-amber">
          {t("pluginSendVeiled")}{" "}
          <button type="button" className="underline" onClick={() => setBare(true)}>
            {t("pluginSendUnveil")}
          </button>
        </span>
      ) : (
        <span className="min-w-0 flex-1 whitespace-pre-wrap [overflow-wrap:anywhere]">
          {sentAs(row.text, words)}
        </span>
      )}
    </div>
  );
}

function Picture({ src, name, onBroken }: { src: string; name: string; onBroken: () => void }) {
  return (
    <>
      <p className="mt-3 text-[12.5px] text-soft">{t("pluginSendPicture")}</p>
      <div className="mt-3 grid max-h-[50vh] place-items-center overflow-auto rounded-[10px] border border-hair p-3">
        <img src={src} alt={name} className="max-h-[46vh] max-w-full" onError={onBroken} />
      </div>
    </>
  );
}

/** All of one thing that would leave, a part at a time, read from the very copy that would be sent. */
export default function SendSeen({
  ticket,
  item,
  spot,
  name,
  back,
  onBack,
  onRead,
}: {
  ticket: string;
  item: SendItem;
  spot: Spot;
  name: string;
  back: RefObject<HTMLButtonElement | null>;
  onBack: () => void;
  /** The last line of a part was on screen. */
  onRead: (part: number, of: number) => void;
}) {
  const [page, setPage] = useState<number | null>(spot.line === null ? 0 : null);
  const [piece, setPiece] = useState<SendPiece>();
  const [failed, setFailed] = useState(false);
  const [words, setWords] = useState("");
  const [sought, setSought] = useState("");
  const [nowhere, setNowhere] = useState(false);
  const [line, setLine] = useState("");
  const [aim, setAim] = useState<number | null>(spot.line);
  // Grows with each search and jump, so one that ends on the part already open goes to its place too.
  const [looked, setLooked] = useState(0);
  const [picture, setPicture] = useState<string | null>(null);
  const [asBytes, setAsBytes] = useState(item.kind !== "picture");
  const list = useRef<HTMLElement>(null);
  const lineField = useId();
  const end = useRef<HTMLParagraphElement>(null);
  const read = useSeenToEnd(end, piece ?? NOTHING);

  useEffect(() => back.current?.focus({ preventScroll: true }), [back]);

  useEffect(() => {
    if (spot.line === null) return;
    void pluginSendFind(ticket, spot.item, { line: spot.line }).then(
      (at) => setPage(at ?? 0),
      () => setFailed(true),
    );
  }, [ticket, spot]);

  useEffect(() => {
    if (item.kind !== "picture") return;
    let live = true;
    void pluginSendPicture(ticket, spot.item).then(
      (src) => live && (src ? setPicture(src) : setAsBytes(true)),
      () => live && setAsBytes(true),
    );
    return () => {
      live = false;
    };
  }, [ticket, spot.item, item.kind]);

  useEffect(() => {
    if (page === null || !asBytes) return;
    let live = true;
    setFailed(false);
    void pluginSendPiece(ticket, spot.item, page).then(
      (one) => live && setPiece(one),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [ticket, spot.item, page, asBytes]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `looked` only says that it was asked again
  useEffect(() => {
    if (!piece) return;
    const at =
      aim === null
        ? list.current?.querySelector("mark")
        : list.current?.querySelector(`[data-line="${aim}"]`);
    if (at) at.scrollIntoView?.({ block: "center" });
    else if (list.current) list.current.scrollTop = 0;
  }, [piece, aim, looked]);

  useEffect(() => {
    if (read && piece) onRead(piece.page, piece.of);
  }, [read, piece, onRead]);

  const goTo = (next: number) => {
    setAim(null);
    setNowhere(false);
    setPage(next);
  };
  const find = () => {
    const again = words === sought && page !== null;
    setSought(words);
    setAim(null);
    void pluginSendFind(ticket, spot.item, { words, after: again ? page : null }).then(
      (at) => {
        setNowhere(at === null && words !== "");
        if (at === null) return;
        setPage(at);
        setLooked((times) => times + 1);
      },
      () => setFailed(true),
    );
  };
  const jump = () => {
    const to = Math.min(Number.parseInt(line, 10), item.lines);
    if (!(to >= 1)) return;
    void pluginSendFind(ticket, spot.item, { line: to }).then(
      (at) => {
        setAim(to);
        setNowhere(false);
        setPage(at ?? 0);
        setLooked((times) => times + 1);
      },
      () => setFailed(true),
    );
  };

  const last = (piece?.of ?? 1) - 1;
  const at = piece?.page ?? 0;
  const text = item.kind === "text";
  return (
    <div data-send-seen>
      <div className="flex items-baseline gap-3">
        <button ref={back} type="button" className={mild} onClick={onBack}>
          {t("pluginSendBack")}
        </button>
        <p className="min-w-0 flex-1 text-[13px] text-ink [overflow-wrap:anywhere]">{name}</p>
        {picture && (
          <button type="button" className={LINK} onClick={() => setAsBytes(!asBytes)}>
            {t(asBytes ? "pluginSendSeePicture" : "pluginSendSeeBytes")}
          </button>
        )}
      </div>
      {!asBytes && picture && (
        <Picture
          src={picture}
          name={name}
          onBroken={() => {
            setPicture(null);
            setAsBytes(true);
          }}
        />
      )}
      {asBytes && (
        <>
          <p className="mt-3 text-[12.5px] text-soft">
            {t(text ? "pluginSendWhole" : "pluginSendUnread")}
          </p>
          <div className="mt-3 flex flex-wrap items-center gap-2">
            <form
              className="flex items-center gap-2"
              onSubmit={(event) => {
                event.preventDefault();
                find();
              }}
            >
              <input
                {...searchField}
                type="search"
                className={`${FIELD} w-56`}
                value={words}
                placeholder={t("pluginSendFind")}
                aria-label={t("pluginSendFind")}
                onChange={(event) => setWords(event.currentTarget.value)}
              />
              <button type="submit" className={mild}>
                {t("pluginSendFindGo")}
              </button>
            </form>
            {text && (
              <form
                className="flex items-center gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  jump();
                }}
              >
                <label htmlFor={lineField} className="text-[11.5px] text-soft">
                  {t("pluginSendLine")}
                </label>
                <input
                  id={lineField}
                  inputMode="numeric"
                  className={`${FIELD} w-20`}
                  value={line}
                  onChange={(event) => setLine(event.currentTarget.value)}
                />
                <button type="submit" className={mild}>
                  {t("pluginSendLineGo")}
                </button>
              </form>
            )}
            <output aria-live="polite" className="text-[11.5px] text-hue-amber">
              {nowhere ? t("pluginSendNowhere") : ""}
            </output>
          </div>
          {failed && (
            <p role="alert" className="mt-3 text-[12.5px] text-urgent">
              {t("pluginSendFailed")}
            </p>
          )}
          <section
            ref={list}
            aria-label={name}
            // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll what would be sent, so Tab has to reach it
            tabIndex={0}
            className="mt-3 h-[44vh] overflow-auto rounded-[10px] border border-hair px-3 py-2 font-mono text-[12.5px] leading-relaxed text-ink"
          >
            {piece?.rows.length === 0 && t("pluginSendEmpty")}
            {piece?.rows.map((row, n) => (
              <Row
                key={`${piece.page}:${row.line}:${n === 0 && row.goesOn}`}
                row={row}
                numbered={text}
                words={sought}
              />
            ))}
            {item.what === "script" && piece && (
              <p
                ref={end}
                // biome-ignore lint/a11y/noNoninteractiveTabindex: a screen reader that does not scroll gets to the end by Tab
                tabIndex={0}
                className="mt-2 font-sans text-[11.5px] text-faint"
              >
                {at === last
                  ? t("pluginRunEnd")
                  : fill("pluginSendPart", String(at + 1), String(last + 1))}
              </p>
            )}
          </section>
          {last > 0 && (
            <div className="mt-2 flex items-center gap-3">
              <button type="button" className={LINK} disabled={at === 0} onClick={() => goTo(0)}>
                {t("pluginSendFirst")}
              </button>
              <button
                type="button"
                className={LINK}
                disabled={at === 0}
                onClick={() => goTo(at - 1)}
              >
                {t("pluginSendBefore")}
              </button>
              <output aria-live="polite" className="text-[11.5px] text-faint tabular-nums">
                {fill("pluginSendPart", String(at + 1), String(last + 1))}
              </output>
              <button
                type="button"
                className={LINK}
                disabled={at === last}
                onClick={() => goTo(at + 1)}
              >
                {t("pluginSendAfter")}
              </button>
              <button
                type="button"
                className={LINK}
                disabled={at === last}
                onClick={() => goTo(last)}
              >
                {t("pluginSendLast")}
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
