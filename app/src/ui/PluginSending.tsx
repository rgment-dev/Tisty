import { type RefObject, useCallback, useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { onTold } from "../api/events";
import {
  type PluginSend,
  pluginSendAnswer,
  type SendItem,
  type SendKey,
  type SendTo,
} from "../api/plugins";
import { weigh } from "../format";
import { fill, locale, perCount, t } from "../locales";
import { useSending } from "../plugins/asking/sending";
import Modal, { UnderTitle } from "./Modal";
import PathSaid from "./PathSaid";
import PluginFrom from "./PluginFrom";
import { mild, risky, strong } from "./Rows";
import { RunsIn, RunTells } from "./RunBeside";
import { useChromeOver, useRestInert } from "./restInert";
import SendSeen, { type Spot } from "./SendSeen";
import { useSeenToEnd } from "./seenToEnd";
import { useSettled } from "./settled";
import { plainToSee } from "./unseen";

const KEYS_SAID = 4;
const LOOKS = new Set(["GET", "HEAD"]);

interface PartsRead {
  readonly read: ReadonlySet<number>;
  readonly of: number;
}

const isWhole = (parts?: PartsRead) => parts !== undefined && parts.read.size === parts.of;

const titleOf = ({ plugin, to, items, withdrawn, link }: PluginSend): string => {
  const name = plainToSee(plugin.name);
  if (withdrawn) return fill(link ? "pluginLinkGoneTitle" : "pluginSendGoneTitle", name);
  if (link && to.kind === "browser")
    return to.host
      ? fill("pluginLinkTitle", name, plainToSee(to.host))
      : fill("pluginLinkBareTitle", name);
  if (to.kind === "browser")
    return to.host
      ? fill("pluginSendOpensAtTitle", name, plainToSee(to.host))
      : fill("pluginSendOpensTitle", name);
  if (to.kind === "script") return fill("pluginSendRunsTitle", name);
  if (to.kind === "folder") return fill("pluginSendWritesTitle", name);
  const reads = LOOKS.has(to.verb) && items.length === 0;
  return fill(reads ? "pluginSendReadsTitle" : "pluginSendTitle", name, plainToSee(to.host));
};

const nameOf = ({ what, name }: SendItem): string => {
  if (what === "text") return [t("pluginSendText"), plainToSee(name)].filter(Boolean).join(" · ");
  if (what === "headers") return t("pluginSendHeaders");
  if (what === "user") return t("pluginSendUser");
  if (what === "input") return t("pluginRunInput");
  return name ? plainToSee(name) : t("pluginSendUnnamed");
};

const aboutOf = ({ what, kind, label, weighs, lines }: SendItem): string =>
  [
    kind !== "text" ? (label ?? t("pluginSendBytes")) : what === "file" && t("pluginSendText"),
    weigh(weighs),
    kind === "text" &&
      perCount("pluginSendLines", lines, { count: lines.toLocaleString(locale()) }),
  ]
    .filter(Boolean)
    .join(" · ");

interface WhereProps {
  readonly to: SendTo;
  readonly address: RefObject<HTMLDivElement | null>;
  readonly end: RefObject<HTMLSpanElement | null>;
}

function Where({ to, address, end }: WhereProps) {
  if (to.kind === "script")
    return (
      <>
        <p className="mt-3 text-[12.5px] text-soft">{t("pluginRunPowers")}</p>
        <p className="mt-1 text-[12.5px] text-hue-amber">{t("pluginSendRunsWhy")}</p>
        <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[12.5px]">
          <dt className="text-faint">{t("pluginRunWith")}</dt>
          <dd className="text-ink">
            <PathSaid at={to.with} />
          </dd>
          <RunsIn {...to} />
          <dt className="text-faint">{t("pluginRunSeconds")}</dt>
          <dd className="text-ink">{to.seconds}</dd>
        </dl>
        <RunTells {...to} />
      </>
    );
  const said = to.kind === "folder" ? to.at : to.address;
  return (
    <section className="mt-3">
      <h3 className="text-[11.5px] text-faint">
        {t(to.kind === "folder" ? "pluginSendFolder" : "pluginSendWhere")}
      </h3>
      {to.kind === "site" && to.from && (
        <p className="mt-0.5 text-[12.5px] text-hue-amber">
          {fill("pluginSendFrom", plainToSee(to.from))}
        </p>
      )}
      <div
        ref={address}
        data-send-address
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll a long address, so Tab has to reach it
        tabIndex={0}
        className="mt-1 max-h-[20vh] overflow-auto rounded-[10px] border border-hair focus:border-urgent focus:outline-none px-3 py-2 text-[12.5px] leading-relaxed text-ink"
      >
        {to.kind === "site" && <span className="mr-2 text-faint">{plainToSee(to.verb)}</span>}
        <PathSaid at={said} />
        <span ref={end} className="block h-px" />
      </div>
    </section>
  );
}

function Items({
  items,
  onSee,
}: {
  items: readonly SendItem[];
  onSee: (item: number, from: HTMLButtonElement) => void;
}) {
  return (
    <ul className="mt-1 divide-y divide-hair rounded-[10px] border border-hair">
      {items.map((one, n) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: what would leave is frozen, and two items may share a name
        <li key={n} className="flex items-start gap-3 px-3 py-2">
          <div className="min-w-0 flex-1 text-[12.5px] leading-relaxed">
            <p className="text-ink [overflow-wrap:anywhere]">
              <bdi>{nameOf(one)}</bdi>
            </p>
            <p className="text-[11.5px] text-soft">{aboutOf(one)}</p>
            {one.begins && one.what !== "headers" && (
              <p className="truncate text-[11.5px] text-faint">{one.begins}</p>
            )}
            {one.misnamed && (
              <p className="text-[11.5px] text-hue-amber">{t("pluginSendMisnamed")}</p>
            )}
          </div>
          <button
            type="button"
            data-send-see={n}
            className={mild}
            aria-label={fill("pluginSendSeeOf", nameOf(one))}
            onClick={(event) => onSee(n, event.currentTarget)}
          >
            {t("pluginSendSee")}
          </button>
        </li>
      ))}
    </ul>
  );
}

function Keys({
  keys,
  more,
  items,
  onSee,
  onAddress,
}: {
  keys: readonly SendKey[];
  more: number;
  items: readonly SendItem[];
  onSee: (spot: Spot, from: HTMLButtonElement) => void;
  onAddress: () => void;
}) {
  const id = useId();
  const said = keys.slice(0, KEYS_SAID);
  const left = keys.length - said.length + more;
  const whereOf = ({ item, line }: SendKey): string => {
    if (item === null) return t("pluginSendKeyAddress");
    const name = nameOf(items[item]);
    return line === null ? name : `${name}, ${fill("pluginSendKeyLine", String(line))}`;
  };
  return (
    <section
      role="alert"
      data-send-keys
      className="rounded-[10px] border border-urgent/40 px-3 py-2.5 text-[12.5px]"
    >
      <h3 className="font-semibold text-urgent">{t("pluginSendKeys")}</h3>
      <ul className="mt-1">
        {said.map((one, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the list is frozen with what would leave
          <li key={n} className="flex items-baseline gap-3 text-ink">
            <span id={`${id}-${n}`} className="min-w-0 flex-1 [overflow-wrap:anywhere]">
              {fill("pluginSendKeyIn", one.named || t("pluginSendKeyBare"), whereOf(one))}
            </span>
            <button
              type="button"
              aria-describedby={`${id}-${n}`}
              className="text-[11.5px] text-soft underline"
              onClick={(event) =>
                one.item === null
                  ? onAddress()
                  : onSee({ item: one.item, line: one.line }, event.currentTarget)
              }
            >
              {t("pluginSendSee")}
            </button>
          </li>
        ))}
      </ul>
      {left > 0 && <p className="text-soft">{perCount("pluginSendKeysMore", left)}</p>}
      <p className="mt-1 text-[11.5px] text-soft">{t("pluginSendKeysWhy")}</p>
    </section>
  );
}

const toMail = (to: SendTo): boolean => to.kind === "browser" && /^mailto:/i.test(to.address);

const carriesMore = (to: SendTo): boolean => to.kind === "browser" && /[?#]/.test(to.address);

function Link({
  to,
  ownWords,
  site,
  always,
  onAlways,
}: {
  to: SendTo;
  ownWords: boolean;
  site: string | null;
  always: boolean;
  onAlways: (on: boolean) => void;
}) {
  return (
    <>
      <p className="mt-3 text-[12.5px] leading-relaxed text-soft">
        {t(ownWords ? "pluginLinkOwnWords" : "pluginLinkWhy")}{" "}
        {t(toMail(to) ? "pluginLinkMail" : "pluginLinkSite")}
      </p>
      {carriesMore(to) && (
        <p className="mt-1.5 text-[12.5px] leading-relaxed text-hue-amber">{t("pluginLinkMore")}</p>
      )}
      {site && (
        <label className="mt-3 flex items-start gap-2 text-[12.5px] leading-relaxed text-ink">
          <input
            type="checkbox"
            className="mt-[3px]"
            checked={always}
            onChange={(event) => onAlways(event.target.checked)}
          />
          <span className="min-w-0 [overflow-wrap:anywhere]">
            {fill("pluginLinkAlways", plainToSee(site))}
            <span className="block text-[11.5px] text-faint">{t("pluginLinkAlwaysWhy")}</span>
          </span>
        </label>
      )}
    </>
  );
}

function Sending({ sending }: { sending: PluginSend }) {
  const { ticket, to, items, keys, keysMore, withKey, withdrawn, link, ownWords, site } = sending;
  const no = useRef<HTMLButtonElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const from = useRef<HTMLButtonElement>(null);
  const address = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLSpanElement>(null);
  const toEnd = useSeenToEnd(end, to);
  const settled = useSettled(withdrawn);
  const [busy, setBusy] = useState(false);
  const [always, setAlways] = useState(false);
  const [spot, setSpot] = useState<Spot>();
  const at = spot?.item;
  // A script is run by whoever read it whole, here as wherever a plugin asks to run one.
  const [parts, setParts] = useState<ReadonlyMap<number, PartsRead>>(() => new Map());
  const why = useId();

  const answer = (yes: boolean) => {
    if (!settled || busy || (yes && unread)) return;
    setBusy(true);
    void pluginSendAnswer(ticket, !yes ? "no" : always ? "always" : "yes")
      .catch(() => undefined)
      .finally(() => setBusy(false));
  };
  const refuse = () => answer(false);

  // Closing the window is a no, whether Tisty asks what closing means or goes to the tray.
  useEffect(() => {
    const shut = () => void pluginSendAnswer(ticket, "no").catch(() => undefined);
    const off = [onTold("closing", shut), onTold("withdrawn", shut)];
    return () => {
      for (const one of off) void one.then((stop) => stop()).catch(() => undefined);
    };
  }, [ticket]);

  useEffect(() => {
    if (withdrawn) no.current?.focus({ preventScroll: true });
  }, [withdrawn]);

  const see = (next: Spot, button: HTMLButtonElement) => {
    from.current = button;
    setSpot(next);
  };
  useEffect(() => {
    if (!spot) from.current?.focus({ preventScroll: true });
  }, [spot]);

  const runs = to.kind === "script";
  // Who wrote the address may have left for its end what they would rather nobody read.
  const unread =
    (link && !toEnd) || items.some((one, n) => one.what === "script" && !isWhole(parts.get(n)));
  const inParts = [...parts.values()].some((one) => one.of > 1);
  const onRead = useCallback(
    (part: number, of: number) => {
      if (at === undefined) return;
      setParts((all) => new Map(all).set(at, { read: new Set(all.get(at)?.read).add(part), of }));
    },
    [at],
  );
  // With a key in it the button that stands out is the one that sends nothing.
  const keyed = keys.length > 0;
  const open = !withdrawn && spot ? items[spot.item] : undefined;
  return (
    <Modal
      title={titleOf(sending)}
      wide={open ? "page" : true}
      first={no}
      onClose={refuse}
      foot={
        <div className="flex items-center justify-end gap-2">
          {runs && !withdrawn && (
            <p id={why} role="status" className="min-w-0 flex-1 text-[11.5px] text-faint">
              {t(!unread ? "pluginRunSeen" : inParts ? "pluginSendUnreadParts" : "pluginRunUnseen")}
            </p>
          )}
          {link && !withdrawn && (
            <p id={why} role="status" className="min-w-0 flex-1 text-[11.5px] text-faint">
              {unread && t("pluginLinkUnread")}
            </p>
          )}
          <button
            ref={no}
            type="button"
            className={keyed ? strong : mild}
            disabled={busy}
            onClick={refuse}
          >
            {t(withdrawn ? "close" : runs ? "pluginRunNo" : link ? "pluginLinkNo" : "pluginSendNo")}
          </button>
          {!withdrawn && (
            <button
              type="button"
              className={keyed ? risky : strong}
              disabled={!settled || busy || unread}
              aria-describedby={runs || link ? why : undefined}
              onClick={() => answer(true)}
            >
              {t(runs ? "pluginRunYes" : link ? "pluginLinkYes" : "pluginSendYes")}
            </button>
          )}
        </div>
      }
    >
      {withdrawn && (
        <p role="status" className="text-[13px] text-ink">
          {t(link ? "pluginLinkGone" : "pluginSendGone")}
        </p>
      )}
      {open && spot && (
        <SendSeen
          key={`${spot.item}:${spot.line}`}
          ticket={ticket}
          item={open}
          spot={spot}
          name={nameOf(open)}
          back={back}
          onBack={() => setSpot(undefined)}
          onRead={onRead}
        />
      )}
      {!withdrawn && (
        // Hidden and not taken away, so the button that opened a part is there to get the focus back.
        <div hidden={open !== undefined}>
          {keyed && (
            <Keys
              keys={keys}
              more={keysMore}
              items={items}
              onSee={see}
              onAddress={() => {
                address.current?.scrollIntoView({ block: "nearest" });
                address.current?.focus();
              }}
            />
          )}
          <Where to={to} address={address} end={end} />
          {link ? (
            <Link to={to} ownWords={ownWords} site={site} always={always} onAlways={setAlways} />
          ) : (
            <>
              <section className="mt-3">
                <h3 className="text-[11.5px] text-faint">
                  {[
                    t(runs ? "pluginRunScript" : "pluginSendWhat"),
                    items.length > 1 && items.length,
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </h3>
                {items.length > 0 ? (
                  <Items
                    items={items}
                    onSee={(item, button) => see({ item, line: null }, button)}
                  />
                ) : (
                  <p className="mt-0.5 text-[12.5px] text-ink">{t("pluginSendBare")}</p>
                )}
                {withKey && (
                  <p className="mt-1.5 text-[12.5px] text-ink">
                    {fill("pluginSendWithKey", plainToSee(withKey))}
                  </p>
                )}
              </section>
              <p className="mt-4 text-[12.5px] leading-relaxed text-soft">{t("pluginSendCheck")}</p>
            </>
          )}
        </div>
      )}
    </Modal>
  );
}

const OWN = "[data-plugin-sending], [data-plugin-passing]";

// Tisty's own, in its own colours, over whatever a plugin shows. No call opens it, closes it, answers it or changes it.
export default function PluginSending() {
  const sending = useSending();
  useRestInert(sending !== null, OWN, true);
  useChromeOver(sending !== null, "sending");
  if (!sending) return null;
  return createPortal(
    <div data-plugin-sending className="tisty-own relative z-[90]">
      <UnderTitle value={<PluginFrom from={sending.plugin} />}>
        <Sending key={sending.ticket} sending={sending} />
      </UnderTitle>
    </div>,
    document.body,
  );
}
