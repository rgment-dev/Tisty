import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { onTold, tellWindows } from "./api/events";
import { pluginCapture, pluginCaptures } from "./api/plugins";
import { quickAsked, quickReady } from "./api/settings";
import { captureLeft, captureLetGo } from "./api/tasks";
import { capture } from "./capturing";
import { copied, type Priority, type Snapshot, shortcut, snapshot } from "./core";
import { every, turnOf } from "./examples";
import { adopt, fill, t } from "./locales";
import {
  type CaptureMode,
  holdWords,
  isPluginMode,
  letWordsGo,
  letWrittenGo,
  type ModeKey,
  modesOf,
  unkept,
  withUnkept,
} from "./plugins/kept/captures";
import { openedFor } from "./plugins/running/wanting";
import { said } from "./quadrants";
import { type Refusal, saidPlainly } from "./refusal";
import { useStored } from "./stored";
import { tipUsed } from "./tipCalls";
import CaptureField, { type CaptureHandle } from "./ui/CaptureField";
import Field from "./ui/Field";
import Glyph from "./ui/Glyph";
import QuickField from "./ui/QuickField";
import { winksNow } from "./wink";

const invited = (): string => (winksNow() ? t("taskWink") : turnOf(every(), Math.random()));

type Mode = "task" | ModeKey;

const turned = (modes: readonly Mode[], was: Mode, back: boolean): Mode =>
  modes[(modes.indexOf(was) + (back ? modes.length - 1 : 1)) % modes.length] ?? "task";

// A plugin's own reason is shown under its name, and never noted down: it may repeat what was written.
const whyNotKept = (problem: unknown, mode: CaptureMode): string => {
  const { code, name } = (problem ?? {}) as Partial<Refusal>;
  if (code === "captureShut") return fill("captureShut", mode.name);
  return code === "captureSaid"
    ? fill("captureSaid", `${mode.name}: ${name}`)
    : saidPlainly(problem);
};

// The marks these two have in the capture; any other icon is drawn as in the rest of the window.
const GLYPHS: Readonly<Record<string, string>> = { pencil: "✎", leaf: "❧" };

// With no word by then of what it was opened for, it goes away: empty, it would swallow what is typed.
const UNANSWERED_MS = 5000;

export default function Quick() {
  const [data, setData] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [kept, setKept] = useState<string>();
  const [round, setRound] = useState(0);
  const [where, setWhere] = useState<Priority>("unset");
  const [chosen, setMode] = useState<Mode>("task");
  // From being put away until a door or a priority opens it: words typed before it is known which would go to a task.
  const [asking, setAsking] = useState(true);
  // Typed while there was no field yet: the first one there is takes it.
  const [early, setEarly] = useState("");
  // Captured as Tisty left, and refused again as it opened: an empty field takes it.
  const [unfiled, setUnfiled] = useState<string | null>(null);
  const [offered, setOffered] = useState<number | null>(null);
  const tasks = useRef<CaptureHandle>(null);
  const typed = useRef("");
  const waits = !data || asking;
  useEffect(() => {
    if (!waits) setEarly("");
  }, [waits]);
  const [known, setKnown] = useState<readonly CaptureMode[]>([]);
  const held = useStored(unkept);
  const plugged = withUnkept(known, held);
  const modes: readonly Mode[] = ["task", ...plugged.map((one) => one.key)];
  const modesNow = useRef(modes);
  modesNow.current = modes;
  // A mode whose plugin went away while it was chosen gives way to a task.
  const mode = modes.includes(chosen) ? chosen : "task";
  const plugin = plugged.find((one) => one.key === mode);
  // Its plugin went, and only the words it did not keep hold the mode here.
  const gone = (one?: CaptureMode) =>
    one !== undefined && !known.some(({ key }) => key === one.key);
  const coming = plugin?.plugin;
  useEffect(() => {
    if (coming && round >= 0) void tellWindows("capturing", coming).catch(() => undefined);
  }, [coming, round]);
  const [handing, setHanding] = useState<ReadonlySet<ModeKey>>(() => new Set());
  const roundNow = useRef(0);
  const finished = useRef((_said: string) => {});
  const modeNow = useRef<Mode>("task");
  modeNow.current = mode;
  roundNow.current = round;
  const going = useRef<ReturnType<typeof setTimeout>>(null);
  const ownKeys = plugin?.shortcut === true;
  const [keys, setKeys] = useState<string | null>(null);
  useEffect(() => {
    if (round < 0) return;
    if (mode !== "task" && !ownKeys) return setKeys(null);
    let live = true;
    const says = (now: string | null) => {
      if (live) setKeys(now);
    };
    shortcut(mode)
      .then(says)
      .catch(() => says(null));
    return () => {
      live = false;
    };
  }, [mode, ownKeys, round]);
  const [example, setExample] = useState(() => t("addTask"));
  // Before the next key is heard, so none falls between one field and the one that takes its place.
  useLayoutEffect(() => {
    document.querySelector<HTMLInputElement>("[data-field] input")?.focus();
  }, [waits, mode, round]);

  useEffect(() => {
    if (mode === "task") return;
    typed.current = "";
    setOffered(null);
  }, [mode]);
  useEffect(() => {
    if (!unfiled || waits || mode !== "task" || offered === round || typed.current) return;
    tasks.current?.write(unfiled);
    setOffered(round);
  }, [unfiled, waits, mode, round, offered]);

  useEffect(() => {
    // Once, as Tisty opens: what was held until now is what may already be written.
    void letWrittenGo();
  }, []);

  useEffect(() => {
    const window = getCurrentWindow();
    let asked = true;
    // Each press and each time it is put away counts, so a late answer never opens it on what is over.
    let presses = 0;
    let patience: ReturnType<typeof setTimeout> | undefined;
    const asks = (on: boolean) => {
      asked = on;
      setAsking(on);
      clearTimeout(patience);
    };
    const away = () => {
      presses++;
      asks(true);
      setEarly("");
      return window.hide();
    };
    const wonders = () => {
      asks(true);
      patience = setTimeout(away, UNANSWERED_MS);
    };

    const look = (opened = false) =>
      Promise.all([snapshot({ most: 0 }), captureLeft().catch(() => null)])
        .then(([fresh, still]) => {
          adopt(fresh.locale);
          setUnfiled(still);
          setData(fresh);
          if (opened) setExample(invited());
        })
        .catch((e) => setError(saidPlainly(e)))
        // After the language is known, so each mode is said in it.
        .then(pluginCaptures)
        .then((open) => setKnown(modesOf(open)))
        // The ones known stay: without its mode, what is being written would turn into a task.
        .catch(() => undefined);

    const stop = window.onFocusChanged(({ payload: focused }) => {
      if (!focused) {
        setWhere("unset");
        // Tisty coming forward right after the shortcut can leave it in sight, with no focus to come back to it.
        void away()
          .then(wondersInSight)
          .catch(() => undefined);
        return;
      }
      if (going.current) clearTimeout(going.current);
      // The event may have come first: starting over would take away the field that is being written in.
      if (asked) {
        setKept(undefined);
        setError(null);
        setRound((n) => n + 1);
        wondersWhy();
      }
      void look(true);
    });

    void look();

    const shows = (next: Mode, priority: Priority) => {
      asks(false);
      setMode(next);
      setWhere(priority);
      setKept(undefined);
      setError(null);
      setRound((n) => n + 1);
    };

    const sows = (priority: Priority | null) => {
      presses++;
      shows("task", priority ?? "unset");
    };
    const filed = onTold("captureFiled", ({ payload }) => {
      if (typed.current.trim() !== payload) return;
      setError(null);
      setRound((n) => n + 1);
    });
    const sown = onTold("sow", ({ payload }) => sows(payload));

    const lands = (next: Mode, again: boolean) => {
      // Already there and not pressed again: the event only came after the answer to the same press.
      if (!asked && modeNow.current === next) return again ? void away() : undefined;
      shows(next, "unset");
    };

    const pressed = (door: string, again: boolean) => {
      const press = ++presses;
      if (door === "task") return lands("task", again);
      if (!isPluginMode(door)) return void away();
      if (modesNow.current.includes(door)) return lands(door, again);
      // Read anew: what was turned on since the last look counts, and what nobody takes never becomes a task.
      wonders();
      void pluginCaptures()
        .then((open) => {
          if (press !== presses) return;
          const fresh = modesOf(open);
          if (!fresh.some((one) => one.key === door)) return void away();
          setKnown(fresh);
          lands(door, again);
        })
        .catch(() => {
          if (press === presses) void away();
        });
    };
    const opened = onTold("door", ({ payload }) => pressed(payload.door, payload.again));
    const wondersWhy = () => {
      wonders();
      const press = presses;
      void quickAsked()
        .then((last) => {
          if (!last || press !== presses) return;
          if (last.priority) sows(last.priority);
          else pressed(last.door, false);
        })
        .catch(() => {
          if (press === presses) void away();
        });
    };
    const wondersInSight = async () => {
      if ((await window.isVisible()) && asked) wondersWhy();
    };
    // One that could not be set never keeps the capture shut: what it was opened for is asked anyway.
    void Promise.allSettled([stop, sown, opened])
      .then(quickReady)
      .then(wondersInSight)
      .catch(() => undefined);

    const leaving = (e: KeyboardEvent) => {
      if (e.key === "Escape") void away();
      if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        setMode(turned(modesNow.current, modeNow.current, e.shiftKey));
        setError(null);
      }
    };
    globalThis.addEventListener("keydown", leaving);

    return () => {
      for (const one of [stop, sown, opened, filed])
        void one.then((off) => off()).catch(() => undefined);
      globalThis.removeEventListener("keydown", leaving);
      if (going.current) clearTimeout(going.current);
      clearTimeout(patience);
    };
  }, []);

  // Held on this computer before it is handed over, and let go only once the plugin says it wrote it.
  const hand = useCallback((to: CaptureMode, text: string, went: boolean): Promise<void> => {
    if (!text.trim()) return Promise.reject({ code: "untitled" });
    const began = roundNow.current;
    const here = () => roundNow.current === began && modeNow.current === to.key;
    holdWords(to, text, Date.now());
    setHanding((was) => new Set(was).add(to.key));
    const open = went ? Promise.resolve() : openedFor(to).then(setKnown);
    return open
      .then(() => pluginCapture(to.plugin, to.id, text))
      .then(
        () => {
          const shown = here();
          letWordsGo(to.key);
          tipUsed("quick-capture").catch(() => {});
          if (shown) finished.current(text.trim());
        },
        (problem) => {
          if ((problem as Partial<Refusal>)?.code !== "captureSlow") holdWords(to, text);
          if (here()) setError(whyNotKept(problem, to));
        },
      )
      .finally(() =>
        setHanding((was) => {
          const left = new Set(was);
          left.delete(to.key);
          return left;
        }),
      );
  }, []);

  if (waits) {
    return (
      <Frame>
        {/* Named for a screen reader alone: most times it is gone before a word of it could be read. */}
        <div className="[&_input]:placeholder:text-transparent">
          <Field icon="" value={early} hint={t("viewOpening")} onChange={setEarly} />
        </div>
        {error && <p className="pt-1 text-[11.5px] text-urgent">{error}</p>}
      </Frame>
    );
  }

  const done = (said: string) => {
    setKept(said);
    going.current = setTimeout(() => void getCurrentWindow().hide(), 900);
  };
  finished.current = done;
  const letGo = (text: string) => {
    setUnfiled(null);
    captureLetGo(text).catch(() => {});
  };
  const switched = (next: Mode) => {
    setMode(next);
    setError(null);
  };
  const waiting = plugged.find((one) => held[one.key] && one.key !== mode && !handing.has(one.key));
  const unsaved =
    !kept && plugin && held[plugin.key] && !handing.has(plugin.key) ? plugin : undefined;
  const orphan = gone(unsaved) ? unsaved : undefined;
  const left = error || kept || (plugin && held[plugin.key]) ? undefined : waiting;

  return (
    <Frame>
      {!kept && (
        <Modes
          mode={mode}
          modes={modes}
          plugged={plugged}
          gone={gone}
          keys={keys}
          onSwitch={switched}
        />
      )}
      {kept ? (
        <p className="flex items-baseline gap-2.5 text-[21px] leading-snug -tracking-[0.011em]">
          <span className="text-[13px] text-accent">✓</span> {kept}
        </p>
      ) : plugin && handing.has(plugin.key) ? (
        <p className="flex items-baseline gap-2.5 text-[21px] leading-snug -tracking-[0.011em]">
          <span className="text-[13px] text-faint">…</span> {held[plugin.key]?.text.trim()}
        </p>
      ) : plugin ? (
        <QuickField
          key={`${plugin.key}-${round}`}
          icon={GLYPHS[plugin.icon] ?? <Glyph name={plugin.icon} />}
          hint={plugin.hint}
          most={plugin.most}
          start={[held[plugin.key]?.text, early].filter(Boolean).join(" ")}
          onTyped={(text) => {
            if (!held[plugin.key]) return;
            if (text) holdWords(plugin, text, held[plugin.key].at);
            else letWordsGo(plugin.key);
          }}
          onKeep={(text) => {
            setError(null);
            return hand(plugin, text, gone(plugin));
          }}
          onError={setError}
        />
      ) : (
        <CaptureField
          key={round}
          ref={tasks}
          start={early}
          invite={where === "unset" ? example : fill("addTo", said(where))}
          lists={data.lists}
          tags={data.tags}
          hints={left ? "never" : "always"}
          onTyped={(text) => {
            const emptied = !text && typed.current !== "";
            typed.current = text;
            if (emptied && unfiled && offered === round) letGo(unfiled);
          }}
          onCapture={(written, edits) => {
            setError(null);
            const asked = where === "unset" ? edits : { ...edits, priority: where };
            return capture(written, {}, asked).then((task) => {
              tipUsed("quick-capture").catch(() => {});
              void tellWindows("captured");
              if (unfiled && offered === round) letGo(unfiled);
              done(task.title);
              return task;
            });
          }}
          onError={setError}
        />
      )}
      {error && !orphan && <p className="pt-1 text-[11.5px] text-urgent">{error}</p>}
      {!error && !kept && !plugin && unfiled && offered === round && (
        <p className="pt-1 text-[11.5px] text-soft">{t("captureHeld")}</p>
      )}
      {!error && unsaved && !orphan && (
        <p className="pt-1 text-[11.5px] text-soft">
          {t(held[unsaved.key].sent ? "captureSlow" : "captureHeld")}
        </p>
      )}
      {orphan && (
        <Unsaved key={orphan.key} text={held[orphan.key].text} error={error} onError={setError} />
      )}
      {left && (
        <button
          type="button"
          onClick={() => switched(left.key)}
          className="max-w-full shrink-0 self-start truncate pt-1 text-left text-[11.5px] text-urgent hover:underline"
        >
          {fill("captureLeft", left.title)}
        </button>
      )}
    </Frame>
  );
}

function Modes({
  mode,
  modes,
  plugged,
  gone,
  keys,
  onSwitch,
}: Readonly<{
  mode: Mode;
  modes: readonly Mode[];
  plugged: readonly CaptureMode[];
  gone: (one?: CaptureMode) => boolean;
  keys: string | null;
  onSwitch: (mode: Mode) => void;
}>) {
  const chosen = plugged.find((one) => one.key === mode);
  const pill = (on: boolean) =>
    `rounded-md px-2 py-px ${on ? "bg-accent-soft text-accent" : "text-faint hover:text-soft"}`;
  return (
    <div className="mb-2 flex items-center gap-1 px-1 text-[11.5px]">
      {modes.map((one) => {
        const added = plugged.find((mode) => mode.key === one);
        const extra = added !== undefined && (!added.official || gone(added));
        const called = added?.title ?? t("modeTask");
        return (
          <button
            key={one}
            type="button"
            aria-pressed={one === mode}
            title={
              extra
                ? `${added.name} · ${added.to}`
                : t(
                    modes.length === 3 && plugged.every((mode) => mode.official)
                      ? "modeSwitch"
                      : "modeNext",
                  )
            }
            onClick={() => onSwitch(one)}
            className={`${extra ? "max-w-32 shrink truncate " : ""}${pill(one === mode)}`}
          >
            {gone(added) ? fill("captureUnsaved", called) : called}
          </button>
        );
      })}
      {/* Whose mode it is and where the words go, so none passes for one of Tisty's. */}
      {chosen && !chosen.official && (
        <span className="min-w-16 flex-1 truncate text-right text-soft">
          {chosen.name} · {chosen.to}
        </span>
      )}
      {keys && (
        <kbd
          title={chosen ? fill("quickModeKeys", chosen.title) : t("quickKeys")}
          className="ml-auto rounded-md bg-hover px-1.5 py-px font-sans text-[11.5px] text-soft"
        >
          {keys}
        </kbd>
      )}
    </div>
  );
}

// The words of a plugin that is gone: nothing sends them to it any more, so they can be taken elsewhere from here.
// One line for all of it: the capture is no taller.
function Unsaved({
  text,
  error,
  onError,
}: Readonly<{
  text: string;
  error: string | null;
  onError: (message: string) => void;
}>) {
  const [taken, setTaken] = useState<string>();
  const action = "shrink-0 text-accent hover:underline";
  return (
    <p className="flex items-baseline gap-3 pt-1 text-[11.5px] text-soft">
      <span title={error ?? undefined} className={`min-w-0 truncate ${error ? "text-urgent" : ""}`}>
        {error ?? t("captureWasHeld")}
      </span>
      <button
        type="button"
        className={action}
        onClick={() =>
          void copied(text)
            .then(() => setTaken(text))
            .catch((problem) => onError(saidPlainly(problem)))
        }
      >
        {t(taken === text ? "asideCopied" : "copyIt")}
      </button>
    </p>
  );
}

function Frame({ children }: Readonly<{ children: React.ReactNode }>) {
  return (
    <div className="relative flex h-full flex-col justify-center overflow-hidden rounded-[10px] border border-hair bg-bg/70 px-[22px] py-5 shadow-lift-tall backdrop-blur-xl">
      {children}
    </div>
  );
}
