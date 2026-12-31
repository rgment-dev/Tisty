import { open as pick } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Design } from "tisty-editor/read";
import { acrossOf, type Head, laidIn, sheetFor } from "tisty-editor/read";
import { agentsTree } from "../agentsSync";
import {
  leavesRoom,
  measureFor,
  RAIL,
  sideWidth,
  useBreadth,
  useChosenBreadth,
  useCompanionRoom,
  useMeasure,
  WIDE_WINDOW,
} from "../breadth";
import type { Citing } from "../citing";
import { docBackToLibrary, docWithTaskAgreed } from "../closing";
import { asPlain } from "../copying";
import {
  docAway,
  docBack,
  docBackable,
  docExport,
  docKeepCompacted,
  docLock,
  docOpened,
  docOrder,
  docPage,
  type Filed,
  type Folded,
  opened,
  type Paper,
  type Task,
  taskOf,
  viewDoc,
} from "../core";
import { freshFence } from "../diagrams";
import { draftTyped, keepDraftsOf } from "../drafts";
import {
  brainstormIn,
  notedIn,
  typeIn,
  withDesign,
  withField,
  withLandscape,
  withPaper,
  withSheets,
} from "../front";
import { setAsideToo } from "../keptAside";
import { caretFor, caretLeft } from "../lastDoc";
import { asideRoom, MIDDLE_FROM } from "../layout";
import { fill, perCount, t } from "../locales";
import { widens } from "../measureMenu";
import { ownSince } from "../ownWrites";
import { filed, type Moved, namesIn, pagesOf, under } from "../paging";
import { placeOf } from "../places";
import { aroundCard, aroundSheet, useCardFell } from "../plugins/around";
import { deletesEntries } from "../plugins/asking/entryDeleting";
import { useAgentsWork } from "../plugins/calls/agents/agentsWork";
import { opensReading, useCardHere, useGivenCard } from "../plugins/cards";
import { useCarried } from "../plugins/carried";
import { type Creating, openedIn } from "../plugins/creating";
import { useHosted } from "../plugins/kept/opened";
import { type AsksBars, withBars } from "../plugins/pluginChoices";
import { PluginOpening } from "../plugins/running/PluginAway";
import PluginMissing from "../plugins/running/PluginMissing";
import PluginSheet, { SheetBorder } from "../plugins/running/PluginSheet";
import { AGENTS_FOLDER } from "../plugins/running/waiting";
import { writesIn } from "../plugins/running/writing";
import { FOLDER, keepersOf, useSheetHere, useSheetWays } from "../plugins/sheets";
import { useCardAhead, useKeysBack, useOverWords } from "../plugins/useCardAhead";
import { useCardsDrawn, useCardsKept, useCardWaited } from "../plugins/useCardStanding";
import { crowd } from "../previews";
import { saidPlainly } from "../refusal";
import { busy, cut, holds, stalledOn, turned, unansweredWords } from "../saving";
import { steady } from "../steady";
import { useStored } from "../stored";
import { sure } from "../sure";
import { chooseTongue, datedAll, dressAll, tonguesOf, twinOf } from "../tongues";
import type { Paging } from "../usePapers";
import { useAcross } from "../watching";
import { type Clash, opening, type Read, remembered } from "../weaving";
import { useDress } from "../windowLook";
import { changedIn, MARK_FADES } from "./anchoring";
import Beside, { trailed } from "./Beside";
import CardsOver from "./CardsOver";
import Contents from "./Contents";
import { type AgentAhead, agentAhead, cardAheadOf, fileOfCard, leftBehind } from "./cardAhead";
import { useCompactedLast } from "./compactedLast";
import { datedOf, datelineOf } from "./Dateline";
import DiaryDoor from "./DiaryDoor";
import { type DocReach, useDocReach } from "./editorReach";
import { Focused, useFocusMode } from "./Focusing";
import GivenCard from "./GivenCard";
import { useHeaderKept } from "./headerKept";
import KeptAside from "./KeptAside";
import LastWords from "./LastWords";
import { PageMore, type Viewing } from "./liveSheet";
import { lendFoot, type Notices, useFootSaid, useOwnedNotices } from "./noticeFoot";
import Picking, { type Picked } from "./Picking";
import { QuietBar } from "./QuietBar";
import { Reader, useStill } from "./ReaderMode";
import Ribbon, { Onward } from "./Ribbon";
import { ClashBar, SaveLine, StuckBar } from "./SaveBars";
import SharedLine from "./SharedLine";
import SideTurn from "./SideTurn";
import { type LoadedSheet, sheetLoaded } from "./sheetLoaded";
import type { PutsBack } from "./sheetProps";
import { pageFor } from "./sheets";
import { sizedPapers } from "./sizedPapers";
import { useSlashAsks } from "./slashAsks";
import { SweepLine } from "./sweepLine";
import { CompactBar, MarkBar, StirredBar } from "./Tidied";
import Tongues, { standingHead } from "./Tongues";
import { laidOver } from "./tableMeanwhile";
import { sameTailless } from "./tails";
import { uncarded, useAgentDoc } from "./useAgentDoc";
import { useCardsShown } from "./useCardsShown";
import { useDocFacts } from "./useDocFacts";
import { useEarlier } from "./useEarlier";
import { type Held, useKeeping } from "./useKeeping";
import { useLastWords } from "./useLastWords";
import { useLeaving } from "./useLeaving";
import { useLinkable } from "./useLinkable";
import { usePdfOut } from "./usePdfOut";
import { cardFor } from "./useProposal";
import { useToldAbove } from "./useToldAbove";
import WaitingHere from "./WaitingHere";
import { useKeptNow, useWholeKeys } from "./wholeKeys";
import { useWordsBackOnReturn, wordsBackAfter } from "./wordsBack";

const GUTTER = 8;
const READABLE = 520;
const NONE: string[] = [];

interface Props {
  open?: string;
  known: Filed[];
  folders?: Folded[];
  onFolder?: (id: string | null) => void;
  onKept: (doc: { id: string; title: string }) => void;
  onPaging?: (put: Paging | null) => void;
  onError: (problem: unknown) => void;
  notices?: Notices;
  onNote?: (text: string) => void;
  onDoc?: (id: string) => void;
  onTag?: (tag: string) => void;
  tags?: readonly string[];
  onShown?: (file: string | null) => void;
  onDrop?: (doc: Filed) => void;
  onDropAll?: (docs: Filed[]) => void;
  onTask?: (task: Task) => void;
  onSeeTask?: (task: Task) => void;
  onTaskDone?: (id: string, title: string) => void;
  onTaskStep?: (id: string, step: string, done: boolean) => void;
  /** Changes each time the window reloads its tasks, so a cited task's card is read again. */
  heard?: unknown;
  onBack?: (doc: Filed) => void;
  onRoom?: (need: number) => void;
  fresh?: number;
  visit?: object;
}

const lastWordsOf = ({ file, id }: Filed): Promise<unknown> | undefined => {
  const all = [busy(file), writesIn([file, id])].filter((one) => one !== undefined);
  return all.length ? Promise.all(all) : undefined;
};

const NO_TAGS: readonly string[] = [];
const NO_HEADS: Head[] = [];
const LANDING_MS = 3000;
// As the core reads it: a type of its own comes before being seen as notes.
const shownAs = (body: string): string | null => typeIn(body) ?? (notedIn(body) ? "ideas" : null);

const NOTES_ROOM = { maxWidth: "95%" };
const FREE_ROOM = {};

export default function Docs({
  open: asked,
  known,
  folders = [],
  onFolder,
  onKept,
  onPaging,
  onError: tell,
  notices,
  onNote,
  onDoc,
  onTag,
  tags = NO_TAGS,
  onShown,
  onDrop,
  onDropAll,
  onTask,
  onSeeTask,
  onTaskDone,
  onTaskStep,
  heard,
  onBack,
  onRoom,
  fresh = 0,
  visit,
}: Props) {
  const [open, setOpen] = useState<Filed | null>(null);
  const [Sheet, setSheet] = useState<LoadedSheet | null>(null);
  const [unopened, setUnopened] = useState<string | null>(null);
  const [body, setBody] = useState("");
  const [packed, setPacked] = useState(0);
  const shaped = useRef("");
  const typed = useRef(0);
  const seen = useRef(0);
  const [coming, setComing] = useState(false);
  const [stirred, setStirred] = useState(false);
  const [lately, setLately] = useState<[number, number] | null>(null);
  // The mark shows where the words changed, then fades, so the page goes back to reading as it was.
  useEffect(() => {
    if (!lately) return;
    const gone = setTimeout(() => setLately(null), MARK_FADES);
    return () => clearTimeout(gone);
  }, [lately]);
  // Once faded, the same change can be marked again from the notice, as long as the notice stays.
  const [markedLast, setMarkedLast] = useState<[number, number] | null>(null);
  // Going back to a version stirs the document too, and the notice then names the version.
  const [wentBackTo, setWentBackTo] = useState<string | null>(null);
  const mark = useCallback((at: [number, number] | null) => {
    setLately(at);
    setMarkedLast(at);
    if (at) setWentBackTo(null);
  }, []);
  useEffect(() => {
    if (stirred) return;
    setMarkedLast(null);
    setWentBackTo(null);
  }, [stirred]);
  const [looking, setLooking] = useState(0);
  const sent = useCallback((said: string) => setPacked(crowd(said)), []);
  const [rechecked, setRechecked] = useState(0);
  const backIsOwn = useRef(false);
  const wovenIn = useCallback(
    (text: string, woven: string, own: boolean) => {
      shaped.current = woven;
      setBody(woven);
      setPacked(crowd(woven));
      backIsOwn.current = own;
      setRechecked((many) => many + 1);
      if (own) return;
      mark(changedIn(text, woven));
      setStirred(true);
    },
    [mark],
  );
  const lastRead = useRef(new Map<string, Read>());
  const onScreen = useRef<string | null>(null);
  const held = useRef<Held | null>(null);
  const missed = useRef(false);
  const pageRead = useRef(0);
  const [clashed, setClashed] = useState<Clash | null>(null);
  const looked = open?.file ?? null;
  const { onError, onUnsaved, onSaved } = useOwnedNotices({ tell, ...notices, onScreen, looked });
  const {
    saving,
    waiting,
    setWaiting,
    heldOpen,
    misheaded,
    saved,
    behind,
    keep,
    flush,
    again,
    hold,
    drop,
    mineStands,
    caughtUp,
    sentOf,
  } = useKeeping({
    ...{ shaped, typed, lastRead, onScreen, held, pageRead, missed, setClashed, onKept, onError },
    ...{ onUnsaved, onSaved, onSent: sent, onWoven: wovenIn },
  });
  const turn = useRef(0);
  const { files: cardsDrawn, stands, drawn: cardStands, gone: cardGone } = useCardsDrawn();
  const {
    ahead,
    held: preparing,
    prepared,
    drawn: cardDrawn,
    settled: cardSettled,
  } = useCardAhead<AgentAhead>(asked, open?.file, stands);
  const { over: overWords, pageShown, behind: pageBehind } = useOverWords(open?.file, leftBehind);
  const cardedIn = useRef((_: Filed): boolean => false);
  const askedNow = useRef(asked);
  askedNow.current = asked;
  const room = useAcross();
  const [shown, setShown] = useState<boolean | null>(null);
  const side = useDress().rightBar;
  const aside = asideRoom(side);
  const wide = room >= WIDE_WINDOW;
  const breadth = useBreadth();
  const taken = useCompanionRoom();
  const spare = room - sideWidth(breadth, wide) - GUTTER - taken;
  const chosenBreadth = useChosenBreadth();
  const [heads, setHeads] = useState<Head[]>([]);
  const sized = useStored(sizedPapers);
  const drawn = useRef<Window | null>(null);
  const [pageNow, setPageNow] = useState<Document | null>(null);
  const putting = useRef<((page: Filed) => boolean) | null>(null);
  const bookNow = useRef(open?.file);
  bookNow.current = open?.file;
  const paged = useRef(onPaging);
  paged.current = onPaging;
  const ordering = useRef<((file: string, before: string | null) => Moved) | null>(null);

  const [backable, setBackable] = useState(false);
  const marked = filed(known, open?.file)?.compacted;
  const [compacted, setCompacted] = useCompactedLast(open, marked);

  useEffect(() => {
    // The step back of a window's own write would take that write off, not what the notice tells.
    if (!(stirred || compacted) || !open || backIsOwn.current) {
      setBackable(false);
      return;
    }
    let mine = true;
    docBackable(open.file)
      .then((can) => {
        if (mine) setBackable(can);
      })
      .catch(() => {
        if (mine) setBackable(false);
      });
    return () => {
      mine = false;
    };
  }, [open, stirred, compacted, saved, rechecked]);

  const unread = useRef<{ at: number; onShown?: () => void } | null>(null);
  // A save that landed wove what was not shown.
  useEffect(() => {
    unread.current = null;
  }, [saved]);

  const reread = useCallback(
    async (file: string, onShown?: () => void) => {
      const sent = sentOf(file);
      const { body: text, print } = await docOpened(file, turned());
      // Words typed meanwhile were written over what was read before, so their own save weaves them into this.
      if (held.current?.id === file || sentOf(file) !== sent) {
        if (onScreen.current === file) unread.current = { at: pageRead.current, onShown };
        return false;
      }
      remembered(lastRead.current, file, { text, print });
      if (onScreen.current !== file) return false;
      pageRead.current += 1;
      shaped.current = text;
      setBody(text);
      setPacked(crowd(text));
      onShown?.();
      return true;
    },
    [sentOf],
  );

  const heldAgain = useCallback((file: string) => {
    if (onScreen.current === file && !held.current)
      held.current = { id: file, body: shaped.current };
  }, []);

  const wentBack = useCallback(async () => {
    if (!open) return;
    const unsaved = () => unansweredWords(open.file) !== undefined;
    if (!unsaved() && !(await sure(`${t("backSure")} ${t("typedSinceGoes")}`))) return;
    if (unsaved()) return onError(t("unsavedStays"));
    drop();
    cut(open.file);
    try {
      const said = await docBack(open.file, turned());
      await reread(open.file, () => {
        setStirred(false);
        setBackable(false);
      });
      onKept(said);
    } catch (e) {
      heldAgain(open.file);
      onError(saidPlainly(e));
    }
  }, [drop, heldAgain, onError, onKept, open, reread]);

  const theirsStands = useCallback(async () => {
    if (!open) return;
    if (!(await sure(t("clashSure")))) return;
    drop();
    cut(open.file);
    reread(open.file, () => {
      setClashed(null);
      setStirred(false);
    }).catch((e) => {
      heldAgain(open.file);
      onError(saidPlainly(e));
    });
  }, [drop, heldAgain, onError, open, reread]);

  const leaving = useRef(flush);
  leaving.current = flush;
  const sending = useRef(again);
  sending.current = again;
  const settled = useRef(onKept);
  settled.current = onKept;

  useEffect(() => {
    const now = () => leaving.current();
    window.addEventListener("blur", now);
    return () => {
      window.removeEventListener("blur", now);
      now();
    };
  }, []);

  useEffect(
    () =>
      holds(() => leaving.current(), {
        resend: () => sending.current(),
        holding: () => held.current !== null,
      }),
    [],
  );

  useEffect(() => {
    if (!open) return;
    const still = known.some((one) => one.file === open.file);
    if (!still || !asked) {
      drop();
      turn.current += 1;
      pageRead.current += 1;
      setOpen(null);
      setBody("");
    }
  }, [asked, known, open, drop]);

  useEffect(() => {
    if (known.length) keepDraftsOf(new Set(known.map((one) => one.file)));
  }, [known]);

  useEffect(() => {
    if (!asked) {
      turn.current += 1;
      setComing(false);
      return;
    }
    if (asked === open?.file && (fresh === seen.current || held.current)) {
      if (fresh !== seen.current) missed.current = true;
      // A round already read lands even when the list refreshes behind it; only typing calls it off.
      if (held.current) turn.current += 1;
      return;
    }
    seen.current = fresh;
    const wanted = known.find((one) => one.file === asked);
    if (!wanted) {
      setComing(false);
      setUnopened(asked);
      return;
    }
    setUnopened(null);
    const before = open?.file;
    const leaving = known.find((one) => one.file === before);
    if (before && before !== asked) {
      if (wanted.pageOf && leaving && wanted.pageOf === leaving.id) {
        from.current = { doc: before, page: asked };
      } else if (from.current?.doc !== asked) {
        from.current = null;
      }
    }
    flush();
    const mine = ++turn.current;
    const wrote_at = typed.current;
    const reading = (lastWordsOf(wanted) ?? Promise.resolve())
      .catch(() => {})
      .then(() => Promise.all([opening(wanted.file), sheetLoaded()]));
    const withCard = before !== wanted.file && cardedIn.current(wanted);
    const words = () => reading.then(([{ body }]) => body);
    const card = () =>
      prepared({
        file: wanted.file,
        read: () => agentAhead(wanted.file, words),
        // Coming from one with no card the page is made anew, and the card is drawn while that lasts.
        room: drawn.current !== null && leaving !== undefined && cardedIn.current(leaving),
      });
    (withCard ? Promise.all([reading, card()]).then(([read]) => read) : reading)
      .then(([{ body: text, print, left, base }, ready]) => {
        if (turn.current !== mine || askedNow.current !== wanted.file) return;
        if (typed.current !== wrote_at) {
          // Somebody typed while this was in flight: reading it back over them would lose the words and drop the caret.
          if (before === wanted.file) return;
          flush();
        }
        cardSettled();
        const last = lastRead.current.get(wanted.file);
        const changed = !left && last !== undefined && !sameTailless(last.text, text);
        const own = changed && ownSince(wanted.file, last.print, print);
        const astir = changed && !own;
        if (changed || before !== wanted.file) {
          backIsOwn.current = own;
          setRechecked((many) => many + 1);
        }
        // A round that brought other things reads this one again; the same words leave the block being written open.
        const same = before === wanted.file && !changed;
        // A draft back from a restart is woven over the body it was typed on, never written over the disk.
        if (left && base !== undefined)
          remembered(lastRead.current, wanted.file, { text: base, print });
        if (left) hold({ id: wanted.file, body: text });
        else remembered(lastRead.current, wanted.file, { text, print });
        pageRead.current += 1;
        shaped.current = text;
        // Words woven in by the window's own save are already told; reading them back is no reason to forget it.
        setStirred((was) => astir || (was && before === wanted.file));
        if (astir) mark(changedIn(last.text, text));
        setSheet(() => ready);
        // Said before it is drawn: what comes meanwhile is still of the one on its way out.
        onScreen.current = wanted.file;
        setOpen((was) => (was ? steady(was, wanted) : wanted));
        setClashed(null);
        if (!same) {
          setBody(text);
          setPacked(crowd(text));
        }
        if (known.some((one) => one.pageOf === wanted.id)) {
          docOrder(wanted.file, text)
            .then((moved) => {
              if (moved) settled.current({ id: wanted.id, title: wanted.title });
            })
            .catch(() => {});
        }
        setComing(false);
      })
      .catch((e) => {
        if (turn.current !== mine) return;
        cardSettled();
        const coming = (e as { code?: string })?.code === "docComing";
        setComing(coming);
        if (coming) {
          setOpen(null);
          return;
        }
        setUnopened(wanted.file);
        onError(saidPlainly(e));
      });
  }, [asked, known, open, flush, hold, onError, fresh, behind, mark, visit, prepared, cardSettled]);

  useEffect(() => {
    onScreen.current = open?.file ?? null;
    onShown?.(open?.file ?? null);
  }, [open, onShown]);

  const footSaid = useFootSaid(body, packed);

  const inPage = useRef<PutsBack>(null);
  const putBack = (words: string) => {
    if (!words.startsWith(head) || !inPage.current?.(words.slice(head.length))) wrote(words);
  };
  const wrote = (text: string, from = open?.file) => {
    if (!open || !from || bolted) return;
    // Words are only ever saved in the document they were written on, whichever one is open when they land.
    if (from !== open.file || from !== onScreen.current) return keptLate(from, text);
    takes(from, text);
  };
  const takes = (file: string, text: string) => {
    typed.current = Date.now();
    // Words typed since move what the mark spoke of, so it cannot be shown again either.
    mark(null);
    // Once the person writes, going back would take their words, not the compaction.
    setCompacted(false);
    setBody(text);
    shaped.current = text;
    const last = busy(file) ? undefined : lastRead.current.get(file);
    const back = last !== undefined && !last.unwoven && sameTailless(last.text, text);
    if (back) {
      // A chapter moved and moved back inside the beat would otherwise be written in the order it passed through.
      setWaiting(false);
      caughtUp(file);
      cut(file);
      if (held.current?.id === file) drop();
      const owed = unread.current;
      unread.current = null;
      // With nothing typed left to save, what was read meanwhile and not shown is shown now.
      if (owed?.at === pageRead.current)
        reread(file, owed.onShown).catch((e) => onError(saidPlainly(e)));
      return;
    }
    // The save waits for a pause; the draft does not, so a crash before the save still keeps the key.
    draftTyped(file, text, lastRead.current.get(file)?.text ?? "");
    hold({ id: file, body: text });
  };

  // Words of a document already left are saved in it at once, over any still waiting there.
  const keptLate = (file: string, words: string, over = lastRead.current.get(file)?.text ?? "") => {
    if (file === onScreen.current) {
      // Open again by now: laid over what it says, which may hold newer words than these.
      const laid = laidOver(over, words, shaped.current);
      return laid === null ? setAsideToo(file, words) : takes(file, laid);
    }
    if (held.current?.id === file) drop();
    draftTyped(file, words, lastRead.current.get(file)?.text ?? "");
    keep(file, words);
  };

  const own = filed(known, open?.file);
  const called = own?.title ?? open?.title ?? "";
  // What the archive holds is read-only, whether the document says so or the folder above it does.
  const shelved = Boolean(own?.away);
  const bolted = Boolean(own?.locked) || shelved;
  const sheetHere = useSheetHere(
    open?.file,
    JSON.stringify([fresh, called, bolted, own?.diary, own?.pageOf, own?.folder]),
  );
  const shows = sheetHere.plain ? null : sheetHere.mounted;
  const ownSheet = shows !== null;
  const agentsWork = useAgentsWork();
  const carded = useAgentDoc(open?.file ?? null, body, ahead);
  const cardDown = useCardFell(open?.file);
  const { plugins } = useHosted();
  const ways = useSheetWays();
  // Seen as Markdown it is a document with no card, whoever would draw one.
  const cardPlain = sheetHere.asked;
  const cardHere = useCardHere(
    open && (carded.held || carded.doc) ? open.file : "",
    String(bolted),
  );
  const { mounted: lent, waiting: lentWaits } = cardHere;
  const lentOn = !cardDown && !cardPlain && (lentWaits || lent !== null);
  const reads = opensReading(cardHere, plugins);
  const agent = uncarded(carded, !lentOn, reads);
  const { reader, still } = useStill(open?.file, bolted, ownSheet, agent);
  const facts = useDocFacts(open?.file, saved);
  // An agent's file is kept byte for byte, so the paper it is shown on stays on this computer.
  const ofAgent = carded.held || carded.doc !== null;
  const laidHere = still || ofAgent;
  const standsAt = JSON.stringify([fresh, bolted, own?.folder, own?.pageOf, own?.kinds]);
  const givenHere = useGivenCard(open && !ofAgent ? open.file : "", standsAt);
  const agentsHold = useMemo(() => agentsTree(folders), [folders]);
  const inAgents = agentsHold.has(own?.folder ?? "");

  const seeTask = (id: string) =>
    taskOf(id)
      .then((one) => (onSeeTask ?? onTask)?.(one))
      .catch((e) => onError(saidPlainly(e)));
  // A task that never reached this machine is only the words it was written with, so it opens nothing.
  const seeCited = (id: string) =>
    taskOf(id)
      .then((one) => (onSeeTask ?? onTask)?.(one))
      .catch(() => {});

  // An agent's file is shown one way: Markdown is for whoever writes on the card, or where the card failed.
  const cardOf = lentWaits
    ? keepersOf(FOLDER, plugins, ways)[0]?.id
    : (lent?.plugin ?? givenHere.mounted?.plugin);
  const fixed = lentOn && ofAgent;
  const { wholeAsked, allAsked } = useWholeKeys(Boolean(open), !still && !fixed, !still);
  // Ctrl+S keeps what is written at once, and the foot of the page says so for a moment.
  const keptNow = useKeptNow(flush);
  useWordsBackOnReturn(Boolean(open));
  const stood = useRef(new Map<string, number>());
  const from = useRef<{ doc: string; page: string } | null>(null);
  const seek = own?.file ? stood.current.get(own.file) : undefined;
  const aimed = useRef<{ file: string; heading: string } | null>(null);
  // The sheet takes the heading as the document opens, so the wish ends with that opening.
  useEffect(() => {
    aimed.current = null;
  }, [open?.file]);
  const anchor = !own?.file
    ? undefined
    : from.current?.doc === own.file
      ? from.current.page
      : aimed.current?.file === own.file
        ? aimed.current.heading
        : undefined;
  const pages = useMemo(() => pagesOf(known, open?.file), [known, open?.file]);
  const [picked, setPicked] = useState<Picked | null>(null);
  const leafy = Boolean(own && !own.pageOf && !brainstormIn(body));
  const { linkable, headsOf } = useLinkable(known, open?.file);
  const slashAsks = useSlashAsks({
    bolted: still,
    leafy,
    lodged: {
      agents: inAgents,
      diary: Boolean(own?.diary),
      agentFile: ofAgent,
    },
    file: open?.file,
    tags,
    linkable,
    headsOf,
    onError,
    onPicked: setPicked,
  });
  const above = under(known, own);
  const sisters = pagesOf(known, above?.file);
  const tongues = useMemo(() => tonguesOf(known, above ?? own), [known, above, own]);
  // Another language opens at the heading the reader stood under, counted, since its words differ.
  const landing = useRef<{ file: string; at: number } | null>(null);
  const landAt = (file: string, at: number) => {
    const landed = { file, at };
    landing.current = landed;
    // A language with no headings yet never reaches the jump, so the wish lapses rather than waiting.
    window.setTimeout(() => {
      if (landing.current === landed) landing.current = null;
    }, LANDING_MS);
    setHeads([]);
    onDoc?.(file);
  };
  const toTongue = (tongue: Filed) => {
    if (!own) return;
    const anchor = tongue.tongue?.[0];
    if (anchor && tongue.lang) chooseTongue(anchor, tongue.lang);
    landAt(twinOf(known, own, tongue).file, standingHead());
  };
  // The sheet lands on the heading once the page settles, as it does on a page's card.
  const toDoc = (named: string, heading?: string) => {
    if (!heading) return onDoc?.(named);
    const file = known.find((one) => one.id === named)?.file ?? named;
    if (file === open?.file) return heads.find((one) => one.id === heading)?.go();
    const wish = { file, heading };
    aimed.current = wish;
    window.setTimeout(() => {
      if (aimed.current === wish) aimed.current = null;
    }, LANDING_MS);
    onDoc?.(file);
  };
  const toCited = (one: Citing) =>
    one.kind === "task" ? seeTask(one.id) : toDoc(one.id, one.under?.[0]?.id);
  useEffect(() => {
    const want = landing.current;
    const reached = heads.filter((one) => one.level > 0);
    if (!want || want.file !== open?.file || !reached.length) return;
    landing.current = null;
    if (want.at >= 0) reached[Math.min(want.at, reached.length - 1)]?.go();
  }, [heads, open?.file]);
  // The panel names the languages when it is open; the bar above the sheet does when it is not.
  const spoken = tongues.length > 0 && (
    <Tongues tongues={tongues} here={(above ?? own)?.id ?? ""} onOpen={toTongue} />
  );
  const told = useMemo(() => (pages.length > 0 ? namesIn(body) : NONE), [body, pages.length]);
  const cardsShown = useCardsShown(known, body, pages, open?.file, heard);
  const past = useEarlier({
    file: open?.file,
    fenced: true,
    title: called || t("untitledDoc"),
    writable: !still && !clashed,
    cardsShown,
    // Words a save could not land are only on the screen, and going back would take them unseen.
    before: async () => {
      await flush();
      if (held.current) return Promise.reject({ code: "unsavedStays" });
    },
    onWentBack: async (said, when) => {
      if (held.current?.id === said.id) drop();
      await reread(said.id, () => {
        mark(null);
        setWentBackTo(when);
        setStirred(true);
        setBackable(true);
      });
      onKept(said);
    },
    onEmptied: () => setBackable(false),
    onError: (e) => onError(saidPlainly(e)),
  });

  const { told: aboveTold, design: aboveWears } = useToldAbove(above?.file, fresh);
  const inOrder = aboveTold
    ? aboveTold
        .map((file) => sisters.find((one) => one.file === file))
        .filter((one): one is Filed => Boolean(one))
    : [];
  const at = inOrder.findIndex((one) => one.file === own?.file);
  const next = at < 0 ? undefined : inOrder[at + 1];

  // With no plugin to draw its type, it is a document like any other.
  const kind = own?.diary ? "diary" : open && !ofAgent ? shownAs(body) : null;
  const drawnAt = useCarried(kind ?? "");
  const awaited = drawnAt === "opening" || (drawnAt === "open" && sheetHere.waiting);
  const settling = kind !== null && !sheetHere.plain && awaited;
  const staged = ownSheet || settling;
  const cardSet = aroundCard(plugins, ways);
  const typeAway = kind !== null && drawnAt === "none" ? { kind } : null;
  cardedIn.current = (one) =>
    cardSet !== null && agentsHold.has(one.folder ?? "") && !sheetHere.sees(one.file);
  const around = shows ? aroundSheet(shows, plugins) : lentOn ? cardSet : null;
  const panelled = around ? around.panel : !settling && !(lentOn && ofAgent);
  // Whoever draws the words lays them out too, so the paper is only how this computer shows them.
  const unlaid = laidHere || staged;
  const focused = useFocusMode(Boolean(open));
  const laid = useMemo(() => laidIn(body), [body]);
  const design = above ? (aboveWears ?? "tisty") : laid.design;
  const leaf =
    (open && (unlaid ? (sized[open.file] ?? laid.paper) : (laid.paper ?? sized[open.file]))) ||
    "a4";
  const sheets = Boolean(open) && laid.sheets;
  const landscape = Boolean(open) && laid.landscape;
  const across = acrossOf(leaf, landscape);
  const least = sheets ? Math.max(MIDDLE_FROM, across + 48) : MIDDLE_FROM;
  const fits = leavesRoom(room, least + aside + taken, chosenBreadth);
  // A view that stands beside takes the place of this column, so the words under it stay where they are.
  const stays = fits && taken === 0;
  useEffect(() => {
    if (stays && shown === true) setShown(null);
  }, [stays, shown]);

  const beside = Boolean(open) && panelled && !focused && (shown ?? stays);
  const forced = Math.max(least, Math.min(least + aside, room - RAIL - GUTTER - taken));
  const need = !open ? 0 : beside ? (fits ? least + aside : forced) : least;
  useLayoutEffect(() => onRoom?.(need), [need, onRoom]);
  const [markdownOf, setMarkdownOf] = useState<string | null>(null);
  useEffect(() => {
    if (reader) setMarkdownOf(null);
  }, [reader]);
  // The lines Tisty keeps above an agent's words are on its card, out of reach of whoever writes under it.
  const keeps = lentOn && ofAgent;
  const plain = keeps && !still && !agent.held && (!reads || carded.writing);
  const head = useHeaderKept({ file: open?.file ?? null, body, keeps, plain, misheaded, carded });
  // A card that comes or goes changes which words the page holds, so it starts over rather than keep some under another head.
  const parted = useRef({ file: "", headed: false, turns: 0 });
  const headOf = useRef(new Map<string, string>());
  const asHeaded = { file: open?.file ?? "", headed: head !== "" };
  const partedNow =
    parted.current.turns +
    Number(parted.current.file === asHeaded.file && parted.current.headed !== asHeaded.headed);
  useLayoutEffect(() => {
    parted.current = { ...asHeaded, turns: partedNow };
    if (open) headOf.current.set(open.file, head);
  });
  const viewing: Viewing = plain
    ? { markdown: true, onTurn: () => undefined }
    : {
        fixed,
        markdown: !fixed && Boolean(open) && markdownOf === open?.file,
        onTurn: (markdown) => setMarkdownOf(markdown ? (open?.file ?? null) : null),
      };
  const bars: AsksBars | undefined = open
    ? (shown) => withBars("doc", open.file, { doc: open.file }, onError, shown)
    : undefined;
  const pageMore = still || plain ? null : <PageMore key={open?.file} {...viewing} bars={bars} />;
  // The day it speaks of stands under the title, on screen as on paper; a sheet or what lies under a card has none.
  const factsHere = open && facts?.file === open.file ? facts : null;
  const onDay = (day: string | null) => {
    reshape((now) => withField(now, "date", day));
    datedAll(own, tongues.length, day, (e) => onError(saidPlainly(e)));
  };
  const dated =
    open && !sheets && !keeps ? datedOf(body, factsHere, laidHere ? undefined : onDay) : undefined;
  // What leaves as PDF, web page or Word says that day as the screen does, without when it was last written.
  const dateline = dated && datelineOf(dated);
  const placed = above ? (
    <Ribbon
      of={above}
      sisters={sisters}
      told={aboveTold}
      here={open?.file ?? ""}
      onOpen={(doc) => onDoc?.(doc.file)}
      view={sheets && pageMore}
    >
      {!beside && spoken}
    </Ribbon>
  ) : (
    ((spoken && !beside) || own?.tongueApart || (sheets && pageMore)) && (
      <div className="ribbon">
        <span className="ribbon-title">{called || t("untitledDoc")}</span>
        {own?.tongueApart && <p role="note">{t("tongueApart")}</p>}
        {!beside && spoken}
        {sheets && pageMore}
      </div>
    )
  );
  const cardPage = { locked: bolted, flush, held, reread, onError };
  // No other view of a document of the agents has room for its card.
  const roomForCard = !ownSheet && !settling;
  const cardNext =
    ahead && ahead.file !== open?.file ? cardAheadOf(ahead, known, cardPage, cardDrawn) : null;
  const waits = cardFor(carded, own, cardPage);
  const lentCard = keeps ? waits : null;
  const over = overWords({ placed, card: lentCard && { card: lentCard } }, !ownSheet && !settling);
  const cardWait = useCardWaited({
    file: open?.file,
    carded: keeps && !ownSheet && !settling,
    drawn: lentCard !== null && cardsDrawn.has(lentCard.file),
    behind: pageBehind,
    whole: over.leaving && over.card !== null,
  });
  const cardsKept = useCardsKept(
    lentCard && leftBehind({ card: lentCard }),
    fileOfCard,
    cardsDrawn,
  );
  const onlyRead = still || agent.held || cardWait.waits;
  // Told as of no document: the one still open goes at once, and its notices with it.
  const noPlace = onlyRead ? undefined : () => tell(t("keyNoPlace"));
  const main = useKeysBack(preparing || cardWait.waits, noPlace);
  const wall = { maxWidth: `${across}px` };
  const sheetOf = useMemo(
    () => (sheets ? sheetFor(leaf, landscape, t("sheetsBreak")) : undefined),
    [leaf, sheets, landscape],
  );
  // The sheet keeps its paper's width; the room around it is the scroller's gutter and bar.
  const sheetRoom = sheets ? { maxWidth: `${across + 48}px` } : FREE_ROOM;

  useEffect(() => pageFor(leaf, landscape), [leaf, landscape]);

  const pdf = usePdfOut({
    ...{ open, known, told, body, drawn, leaf, landscape, design, dateline, called, onError },
  });

  useLeaving({ book: pdf.leaves, called: called || t("untitledDoc"), design, dateline, onError });

  // How a document is laid out is the same in all its languages, so a change goes to each.
  const dressAlike = (now: string, design?: Design) =>
    dressAll(own, tongues.length, now, (e) => onError(saidPlainly(e)), design);

  const reshape = (made: (now: string) => string, design?: Design) => {
    if (!open || unlaid) return;
    const now = made(held.current?.id === open.file ? held.current.body : body);
    wrote(now);
    dressAlike(now, design);
  };

  const dressIn =
    unlaid || above ? undefined : (one: Design) => reshape((now) => withDesign(now, one), one);

  const keptBeside = () => {
    if (beside) setShown(true);
  };

  const turnSheets = (on: boolean) => {
    if (on) keptBeside();
    reshape((now) => withSheets(on ? now : withLandscape(now, false), on));
  };

  const turnLandscape = (turned: boolean) => {
    if (sheets) keptBeside();
    reshape((now) => withLandscape(now, turned));
  };

  // Picking a paper lays the document on it, except where nothing may be written and it only changes how it is seen.
  const resize = (paper: Paper) => {
    if (!open) return;
    if (sheets || !unlaid) keptBeside();
    const { [open.file]: _, ...others } = sized;
    const now = unlaid ? { ...others, [open.file]: paper } : others;
    sizedPapers.put(now);
    reshape((latest) => withPaper(withSheets(latest, true), paper));
  };
  const narrowest = sheets ? across + 48 : READABLE;
  const reserve = beside && spare - aside >= narrowest ? aside : 0;
  const place = open
    ? trailed(folders, open.folder ?? null)
        .map((one) => one.name)
        .join(" / ")
    : "";
  // A diagram just written waits for its save, so the diagram window finds it on disk.
  const drawNew = (source: string, write: () => boolean, create: Creating) => {
    const file = open?.file;
    if (!file) return;
    const pending = held.current?.id === file ? held.current.body : undefined;
    const before = pending ?? lastRead.current.get(file)?.text ?? "";
    if (!write()) return;
    // Its own save, once it has landed, says what the disk holds now; an older one still running does not.
    (flush() ?? busy(file) ?? Promise.resolve())
      .then(() => {
        const now = lastRead.current.get(file)?.text ?? "";
        const fresh = freshFence(before, now, source, create.item.language);
        if (!fresh || own?.diary) return;
        const paper = { id: "", file, title: called, place };
        return openedIn(create, paper, fresh.fence.at, fresh.nth, source);
      })
      .catch((e) => onError(saidPlainly(e)));
  };
  const measure = useMeasure(open?.id);
  const widensHere = !staged && !!own && widens(placeOf(own, { docs: known, folders }));
  const docReachNow = useRef<() => DocReach | null>(() => null);
  docReachNow.current = () =>
    open && staged
      ? { id: open.id, history: past.show, turns: true }
      : open
        ? {
            id: open.id,
            history: past.show,
            design: dressIn && { now: design, set: dressIn },
            sheets: laidHere ? undefined : { on: sheets, set: (on) => turnSheets(on) },
            landscape: laidHere || !sheets ? undefined : { on: landscape, set: turnLandscape },
            widens: widensHere,
            turns: !fixed,
          }
        : null;
  useDocReach(docReachNow);
  const listed = useRef(known);
  listed.current = known;
  const waitsFor = useCallback((file: string) => {
    const wanted = listed.current.find((one) => one.file === file);
    return wanted && lastWordsOf(wanted);
  }, []);
  const [waited, waitOn] = useLastWords(asked === open?.file ? undefined : asked, waitsFor);
  const goBack = () => {
    turn.current += 1;
    // Opened again rather than shown as it stood: its own last words may be on their way too.
    setOpen(null);
    if (open) onDoc?.(open.file);
    else onFolder?.(known.find((one) => one.file === asked)?.folder ?? null);
  };
  // Said before the card answers, so the line over it stays from one document to the next.
  const drawnBy = sheetHere.mounted?.plugin ?? (cardDown ? undefined : cardOf);
  const turnSheet = (plain: boolean) => {
    flush();
    const kept = (open && busy(open.file)) ?? Promise.resolve();
    void kept.catch(() => undefined).then(() => sheetHere.turn(plain));
  };
  const sheetFailed = (name: string) => {
    sheetHere.turn(true);
    onError(fill("pluginSheetStopped", name));
  };
  const mounted = cardPlain ? null : givenHere.mounted;
  const given = { page: cardPage, stands: saved, onKept, writing: !onlyRead, mounted };
  const keptHere = keptNow && open && !clashed && heldOpen !== open.file && !stalledOn(open.file);
  return (
    <main
      ref={main}
      inert={preparing}
      className="relative flex min-w-0 flex-1 flex-col overflow-hidden bg-desk"
    >
      <div data-tauri-drag-region className="h-strip shrink-0" />
      {open && panelled && !focused && (
        <SideTurn does={beside ? "hide" : "show"} onTurn={() => setShown(!beside)} />
      )}
      {beside && open && (
        // Read before the page, which keeps Tab for its own writing and would never let it through.
        <Beside
          shape={side}
          over={reserve === 0}
          title={called}
          paper={open.file}
          doc={known.find((one) => one.file === open.file)?.id}
          onError={onError}
          onKeep={flush}
          onEarlier={past.show}
          withTask={known.find((one) => one.file === open.file)?.withTask}
          namesTask={!unlaid && known.find((one) => one.file === open.file)?.namesTask}
          onTask={seeTask}
          onMother={(task) => reshape((now) => withField(now, "with_task", task))}
          onBack={
            // Held by an agent's folder, a closed task's document is not gone and has nothing to give back.
            (() => {
              const here = known.find((one) => one.file === open.file);
              return here?.goneWithTask || here?.withTask?.waits
                ? () => {
                    const file = open.file;
                    Promise.resolve(flush())
                      .then(() => docBackToLibrary(file))
                      .then(() => reread(file))
                      .then(() => onKept({ id: file, title: called }))
                      .catch(onError);
                  }
                : undefined;
            })()
          }
          onAgree={() => {
            docWithTaskAgreed(open.file)
              .then(() => onKept({ id: open.file, title: called }))
              .catch(onError);
          }}
          body={body}
          bodies={pdf.bodies}
          tags={known.find((one) => one.file === open.file)?.tags ?? NO_TAGS}
          kept={saved}
          heads={staged ? NO_HEADS : heads}
          pages={above ? sisters : pages}
          up={above}
          onPage={(one) => onDoc?.(one.file)}
          onCited={toCited}
          leaf={leaf}
          onLeaf={resize}
          sheets={sheets}
          landscape={landscape}
          onSheets={unlaid ? undefined : turnSheets}
          onLandscape={unlaid ? undefined : turnLandscape}
          design={design}
          onDesign={dressIn}
          measure={measure}
          onMeasure={widensHere ? (one) => measureFor(open.id, one) : undefined}
          making={pdf.making}
          trail={trailed(folders, known.find((one) => one.file === open.file)?.folder ?? null)}
          tongues={tongues}
          onTongue={toTongue}
          onFolder={onFolder}
          onCopy={() => {
            asPlain(open.file)
              .then(() => onShown?.(open.file))
              .catch((e) => onError(saidPlainly(e)));
          }}
          onTakeOut={() => {
            pick({ directory: true })
              .then((at) => (typeof at === "string" ? docExport(open.file, at) : null))
              .then((took) => {
                if (took === null) return;
                if (took.missed > 0) {
                  onError(perCount("takenShorter", took.missed));
                } else if (took.left > 0) {
                  onError(perCount("takenLesser", took.left));
                }
              })
              .catch((e) => onError(saidPlainly(e)));
          }}
          onApart={() =>
            void viewDoc({
              id: open.id,
              file: open.file,
              title: called || t("untitledDoc"),
              place,
            }).catch((e) => onError(saidPlainly(e)))
          }
        />
      )}
      <div
        className="flex min-h-0 flex-1 flex-col motion-safe:transition-[padding] motion-safe:duration-150"
        style={{ paddingRight: reserve }}
      >
        {waited ? (
          <LastWords style={wall} asks={waited === "asks"} onWait={waitOn} onBack={goBack} />
        ) : open ? (
          <div
            data-measure={measure}
            style={staged ? NOTES_ROOM : sheetRoom}
            className="relative mx-auto flex min-h-0 w-full flex-1 flex-col"
          >
            <div
              data-bar-slot="desk"
              data-keeps-writing=""
              className="absolute top-2 left-full z-10 ml-3"
            />
            {drawnBy && !focused && (
              <SheetBorder
                plugin={drawnBy}
                plain={sheetHere.asked}
                always={!sheetHere.mounted}
                onTurn={turnSheet}
                shared={
                  !panelled && (
                    <SharedLine
                      id={open.id}
                      title={called || t("untitledDoc")}
                      onKeep={flush}
                      onError={(problem) => onError(saidPlainly(problem))}
                    />
                  )
                }
              >
                {own?.diary && sheetHere.mounted && (
                  <DiaryDoor onError={(e) => onError(saidPlainly(e))} />
                )}
              </SheetBorder>
            )}
            <PluginMissing
              undrawn={shows ? null : ofAgent && !cardSet ? AGENTS_FOLDER : typeAway}
              className="px-4 pb-2"
            />
            {settling ? (
              <PluginOpening key={open.file} />
            ) : shows ? (
              <>
                <GivenCard key={open.id} {...given} open={open} tight onFailed={givenHere.failed} />
                <PluginSheet
                  key={open.file}
                  file={open.file}
                  mounted={shows}
                  body={body}
                  saved={saved}
                  onFailed={sheetFailed}
                  deletesEntries={deletesEntries}
                />
              </>
            ) : (
              Sheet && (
                <Sheet
                  key={partedNow}
                  sheet={sheetOf}
                  design={design}
                  lang={own?.lang}
                  onPage={(page, words) => {
                    drawn.current = page;
                    setPageNow(page?.document ?? null);
                    pageShown(page && words === body.slice(head.length));
                  }}
                  file={open.file}
                  place={place}
                  wholeable
                  windowless={own?.diary}
                  left={{ caret: caretFor(open.file), onCaret: caretLeft }}
                  view={viewing}
                  more={!sheets && pageMore}
                  wholeAsked={wholeAsked}
                  allAsked={allAsked}
                  lately={stirred ? lately : null}
                  looking={looking}
                  onOwn={(file) => {
                    const page = known.find((one) => one.file === file);
                    if (page)
                      docPage(page.id)
                        .then(() => onKept({ id: page.id, title: page.title }))
                        .catch((e) => onError(saidPlainly(e)));
                  }}
                  onFail={(e) => onError(saidPlainly(e))}
                  onNote={onNote}
                  cardsShown={cardsShown}
                  onTask={seeCited}
                  onTaskDone={onTaskDone}
                  onTaskStep={onTaskStep}
                  value={body.slice(head.length)}
                  seek={seek}
                  anchor={anchor}
                  onSeen={(at) => {
                    if (own?.file) stood.current.set(own.file, at);
                  }}
                  reading={onlyRead}
                  limited={ofAgent}
                  rolls={keeps}
                  veiled={cardWait.waits}
                  label={called || t("untitledDoc")}
                  onDoc={toDoc}
                  onTag={onTag}
                  onDesign={dressIn}
                  dated={viewing.markdown ? undefined : dated}
                  above={
                    <>
                      {!cardWait.waits && over.placed}
                      <CardsOver
                        over={over}
                        ahead={cardNext}
                        kept={cardsKept}
                        wait={cardWait}
                        writing={!still && !agent.held}
                        onStands={cardStands}
                        onGone={cardGone}
                        onFailed={sheetFailed}
                      />
                      <GivenCard key={open.file} open={open} {...given} onFailed={sheetFailed} />
                    </>
                  }
                  belowFolds={!above}
                  below={
                    above
                      ? next && <Onward next={next} onOpen={(doc) => onDoc?.(doc.file)} />
                      : pages.length > 0 && (
                          <Contents
                            pages={pages}
                            told={told}
                            onOpen={(page) => onDoc?.(page.file)}
                            onPut={
                              still
                                ? undefined
                                : (page) => {
                                    if (putting.current?.(page) === false) {
                                      onError(t("leafNeedsTitle"));
                                    }
                                  }
                            }
                            onMove={
                              still
                                ? undefined
                                : (page, before) => {
                                    const how = ordering.current?.(page.file, before);
                                    const named = page.title || t("untitledDoc");
                                    if (how === "held") onError(fill("leafStaysPut", named));
                                    if (how === "unseen") onError(fill("leafInText", named));
                                    if (how === "titled") onError(fill("leafWouldName", named));
                                    return how;
                                  }
                            }
                          />
                        )
                  }
                  onOpen={(reference) => opened(reference).catch((e) => onError(saidPlainly(e)))}
                  onWrite={(text, from = open.file) =>
                    // Each document's words go under its own header, never under that of the one on screen.
                    wrote(
                      (from === open.file ? head : (headOf.current.get(from) ?? "")) + text,
                      from,
                    )
                  }
                  putsBack={inPage}
                  onKeep={(words, over) =>
                    keptLate(open.file, head + words, over === undefined ? undefined : head + over)
                  }
                  onAside={(words) => setAsideToo(open.file, head + words)}
                  onOutline={setHeads}
                  onInsert={(put) => {
                    const named =
                      put && !still ? (page: Filed) => put(page.file, page.title) : null;
                    putting.current = named;
                    paged.current?.(
                      named && ((page, book) => (bookNow.current === book ? named(page) : null)),
                    );
                  }}
                  onOrder={(move) => {
                    ordering.current = move;
                  }}
                  asking={slashAsks}
                  kept={!saving && !waiting}
                />
              )
            )}
          </div>
        ) : coming ? (
          <div role="status" aria-live="polite" style={wall} className="mx-auto w-full px-10">
            <p className="text-[12.5px] text-faint">{t("docComingHere")}</p>
            <span
              aria-hidden="true"
              className="mt-2.5 block h-0.5 w-32 overflow-hidden rounded-full bg-line"
            >
              <span className="sliding block h-full w-1/3 rounded-full bg-soft" />
            </span>
          </div>
        ) : asked && (unopened !== asked || !known.length) ? null : (
          <p style={wall} className="mx-auto w-full px-10 text-[12.5px] text-faint">
            {t("pickADoc")}
          </p>
        )}
        <SaveLine style={wall} saving={saving} said={keptHere ? t("docKeptNow") : footSaid} />
        <div ref={lendFoot} style={wall} className="mx-auto w-full px-10 empty:hidden" />
        <SweepLine file={open?.file} />
        {open && !clashed && heldOpen === open.file ? (
          <StuckBar
            style={wall}
            said={t("documentHeldOpen")}
            now={t("saveHeldTryNow")}
            onAgain={again}
          />
        ) : (
          open &&
          !saving &&
          !clashed &&
          stalledOn(open.file) && <StuckBar style={wall} onAgain={again} />
        )}
        {open && !clashed && (
          <KeptAside
            key={open.file}
            file={open.file}
            style={wall}
            writable={!still}
            onPutBack={putBack}
            onError={onError}
          />
        )}
        {stirred && !clashed && !compacted && open && (
          <StirredBar
            style={wall}
            // The words speak of the mark only while it is there to be seen.
            said={
              wentBackTo
                ? fill("earlierWentBack", wentBackTo)
                : t(lately ? "docStirred" : "docStirredFaded")
            }
            see={
              lately || markedLast
                ? {
                    label: t(lately ? "docStirredSee" : "docStirredAgain"),
                    onPick: () => {
                      if (!lately) setLately(markedLast);
                      setLooking((many) => many + 1);
                    },
                  }
                : undefined
            }
            onBack={backable ? () => void wentBack() : undefined}
            onGone={() => setStirred(false)}
          />
        )}
        {clashed && open && (
          <ClashBar
            style={wall}
            torn={clashed.torn}
            front={clashed.front}
            onMine={() => mineStands(open.file)}
            onTheirs={theirsStands}
          />
        )}
        {shelved && open && (
          <div
            role="status"
            style={wall}
            className="mx-auto mb-2 flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-10 text-[11.5px]"
          >
            <span className="text-soft">
              {own?.archived ? t("docShelved") : own?.pageOf ? t("heldShelved") : t("heldByFolder")}
            </span>
            {(own?.archived || own?.pageOf) && (
              <button
                type="button"
                onClick={() => {
                  const which = own.archived ? own.id : (own.pageOf as string);
                  if (own.archived && !own.pageOf) {
                    if (onBack) return onBack(own);
                    return;
                  }
                  docAway(which, false)
                    .then(() => onKept({ id: open.id, title: called }))
                    .catch((e) => onError(saidPlainly(e)));
                }}
                className="rounded-[10px] border border-line px-2 py-0.5 text-[11.5px] hover:bg-hover"
              >
                {own.archived ? t("bringBack") : t("bringBackHolder")}
              </button>
            )}
          </div>
        )}
        {own?.compacted && open && !shelved && (
          <CompactBar
            own={own}
            style={wall}
            last={compacted}
            backable={backable}
            onUndo={() => void wentBack()}
            onKeep={() =>
              docKeepCompacted(own.id)
                .then(() => onKept({ id: open.id, title: called }))
                .catch((e) => onError(saidPlainly(e)))
            }
          />
        )}
        {own?.flagged && open && !shelved && (
          <MarkBar
            own={own}
            known={known}
            style={wall}
            onKept={() => onKept({ id: open.id, title: called })}
            onError={onError}
            onAway={() =>
              docAway(own.id, true)
                .then(() => onKept({ id: open.id, title: called }))
                .catch((e) => onError(saidPlainly(e)))
            }
            onDrop={onDrop}
            onDropAll={onDropAll}
            onDoc={onDoc}
            onTask={onTask}
          />
        )}
        <WaitingHere
          doc={own && open && !shelved ? open.file : null}
          card={waits}
          carded={roomForCard && lentOn}
          went={!agentsWork}
          page={cardPage}
          style={wall}
        />
        {bolted && !shelved && open && (
          <div
            role="status"
            style={wall}
            className="mx-auto mb-2 flex w-full flex-wrap items-center gap-x-3 gap-y-1 px-10 text-[11.5px]"
          >
            <span className="text-soft">{t("docBolted")}</span>
            <button
              type="button"
              onClick={() =>
                Promise.all(
                  [own?.id, own?.pageOf]
                    .filter((one): one is string => typeof one === "string")
                    .map((one) => docLock(one, false)),
                )
                  .then(() => onKept({ id: open.id, title: called }))
                  .catch((e) => onError(saidPlainly(e)))
              }
              className="rounded-[10px] border border-line px-2 py-0.5 text-[11.5px] hover:bg-hover"
            >
              {t("unlockIt")}
            </button>
          </div>
        )}
      </div>
      {open && <Focused body={body} page={pageNow} />}
      {open && <Reader doc={open.file} on={reader} page={pageNow} />}
      {open && <QuietBar page={pageNow} still={reader} />}
      {pdf.view}

      {picked && (
        <Picking
          picked={picked}
          own={own}
          pages={pages}
          others={known.filter((one) => one.file !== open?.file && !one.away)}
          onMade={onKept}
          onLost={(doc) => picked.file === open?.file && putting.current?.(doc) === true}
          onError={(problem) => onError(saidPlainly(problem))}
          onDone={wordsBackAfter(() => setPicked(null))}
          onDrawn={drawNew}
        />
      )}

      {past.view}
    </main>
  );
}
