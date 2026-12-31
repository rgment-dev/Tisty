import { getCurrentWindow } from "@tauri-apps/api/window";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import {
  type RecordAsked,
  type RecordTrouble,
  recordingAsked,
  recordingEnded,
  recordingHolds,
  recordingTaken,
} from "./api/recording";
import { adopt, fill, t } from "./locales";
import {
  clocked,
  type Going,
  lettingGo,
  listened,
  record,
  shot,
  type Take,
  troubleOf,
} from "./recorder";
import { saidPlainly } from "./refusal";
import { mild, strong } from "./ui/Rows";

const LOOKS_EVERY_MS = 100;

type Phase =
  | { readonly at: "ready"; readonly trouble?: RecordTrouble }
  | { readonly at: "opening" }
  | { readonly at: "recording"; readonly going: Going; readonly since: number }
  | { readonly at: "camera"; readonly stream: MediaStream }
  | { readonly at: "taken"; readonly take: Take; readonly url: string }
  | { readonly at: "sending"; readonly take: Take; readonly url: string };

const holds = ({ at }: Phase) => at === "recording" || at === "taken" || at === "sending";

const letGo = (phase: Phase) => {
  if (phase.at === "recording") phase.going.drop();
  if (phase.at === "camera") lettingGo(phase.stream);
  if (phase.at === "taken" || phase.at === "sending") URL.revokeObjectURL(phase.url);
};

const TROUBLES = {
  sound: { barred: "recordBarredSound", absent: "recordAbsentSound", failed: "recordFailedSound" },
  photo: { barred: "recordBarredPhoto", absent: "recordAbsentPhoto", failed: "recordFailedPhoto" },
} as const;

export default function Recording() {
  useState(() => adopt(new URLSearchParams(window.location.search).get("locale") ?? undefined));
  const [asked, setAsked] = useState<RecordAsked>();
  useEffect(() => {
    void recordingAsked()
      .then(setAsked)
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    if (!asked) return;
    const window = getCurrentWindow();
    void window.show().then(() => window.setFocus());
  }, [asked]);
  return asked ? <Recorder asked={asked} /> : null;
}

function Recorder({ asked }: { readonly asked: RecordAsked }) {
  const { kind, seconds, who } = asked;
  const sound = kind === "sound";
  const [phase, setPhase] = useState<Phase>({ at: "ready" });
  const [leaving, setLeaving] = useState(false);
  const [refused, setRefused] = useState<string>();
  const now = useRef(phase);
  const gone = useRef(false);

  const goes = useCallback((next: Phase) => {
    if (holds(next) !== holds(now.current)) void recordingHolds(holds(next)).catch(() => undefined);
    now.current = next;
    setPhase(next);
  }, []);

  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      letGo(now.current);
    };
  }, []);

  const ends = () => {
    const { current } = now;
    letGo(current);
    void recordingEnded((current.at === "ready" && current.trouble) || "declined");
  };

  useEffect(() => {
    const heard = getCurrentWindow().onCloseRequested((event) => {
      const { current } = now;
      event.preventDefault();
      if (current.at === "recording" || current.at === "taken") return setLeaving(true);
      if (current.at === "sending") return;
      letGo(current);
      void recordingEnded((current.at === "ready" && current.trouble) || "declined");
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, []);

  const took = (take: Take | undefined) => {
    if (gone.current) return;
    if (!take) return goes({ at: "ready", trouble: "failed" });
    goes({ at: "taken", take, url: URL.createObjectURL(take.blob) });
  };

  const begins = async () => {
    const before = now.current;
    setRefused(undefined);
    goes({ at: "opening" });
    let stream: MediaStream | undefined;
    try {
      stream = await listened(kind);
      if (gone.current) return lettingGo(stream);
      letGo(before);
      if (!sound) return goes({ at: "camera", stream });
      goes({ at: "recording", going: record(stream, seconds, took), since: performance.now() });
    } catch (error) {
      lettingGo(stream);
      if (gone.current) return;
      const trouble = troubleOf(error);
      if (before.at !== "taken" || stream) return goes({ at: "ready", trouble });
      setRefused(t(TROUBLES[kind][trouble]));
      goes(before);
    }
  };

  const shoots = async (video: HTMLVideoElement | null) => {
    if (phase.at !== "camera" || !video?.videoWidth) return;
    try {
      const blob = await shot(video);
      lettingGo(phase.stream);
      took({ blob, seconds: 0 });
    } catch {
      lettingGo(phase.stream);
      took(undefined);
    }
  };

  const uses = async () => {
    if (phase.at !== "taken") return;
    goes({ ...phase, at: "sending" });
    try {
      await recordingTaken(new Uint8Array(await phase.take.blob.arrayBuffer()));
    } catch (problem) {
      setRefused(saidPlainly(problem));
      goes(phase);
    }
  };

  const film = useRef<HTMLVideoElement>(null);
  const cancel = (said: "cancel" | "recordDiscard") => (
    <button type="button" className={mild} onClick={ends}>
      {t(said)}
    </button>
  );

  const answers = () => {
    if (leaving)
      return (
        <>
          {cancel("recordDiscard")}
          <button type="button" className={strong} onClick={() => setLeaving(false)}>
            {t("recordStay")}
          </button>
        </>
      );
    if (phase.at === "recording")
      return (
        <>
          {cancel("recordDiscard")}
          <button type="button" className={strong} onClick={phase.going.stop}>
            {t("recordStop")}
          </button>
        </>
      );
    if (phase.at === "camera")
      return (
        <>
          {cancel("cancel")}
          <button type="button" className={strong} onClick={() => void shoots(film.current)}>
            {t("recordShoot")}
          </button>
        </>
      );
    if (phase.at === "taken" || phase.at === "sending") {
      const busy = phase.at === "sending";
      return (
        <>
          <button type="button" className={mild} disabled={busy} onClick={ends}>
            {t("recordDiscard")}
          </button>
          <button type="button" className={mild} disabled={busy} onClick={() => void begins()}>
            {t(sound ? "recordAgain" : "recordShootAgain")}
          </button>
          <button type="button" className={strong} disabled={busy} onClick={() => void uses()}>
            {t("recordUse")}
          </button>
        </>
      );
    }
    const trouble = phase.at === "ready" ? phase.trouble : undefined;
    const start = sound ? "recordStart" : "recordCamera";
    return (
      <>
        {cancel("cancel")}
        <button
          type="button"
          className={strong}
          disabled={phase.at === "opening"}
          onClick={() => void begins()}
        >
          {t(trouble ? "tryAgain" : start)}
        </button>
      </>
    );
  };

  const trouble = phase.at === "ready" ? phase.trouble : undefined;
  const alert = refused ?? (trouble && t(TROUBLES[kind][trouble]));

  return (
    <main className="flex h-screen flex-col gap-3 px-5 py-4">
      <p className="text-[12.5px] leading-relaxed text-soft">
        {fill(sound ? "recordSoundWhy" : "recordPhotoWhy", who)}
      </p>
      <div className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3">
        {sound ? <Sound phase={phase} seconds={seconds} /> : <Photo phase={phase} film={film} />}
      </div>
      {alert && (
        <p role="alert" className="text-[12.5px] text-urgent">
          {alert}
        </p>
      )}
      <div className="flex items-center justify-end gap-2">
        {leaving && (
          <p className="mr-auto text-[12.5px]">{t(sound ? "recordLeave" : "recordLeavePhoto")}</p>
        )}
        {answers()}
      </div>
    </main>
  );
}

const Lit = ({ children }: { readonly children: ReactNode }) => (
  <p role="status" className="flex items-center gap-2 text-[12.5px] text-urgent">
    <span aria-hidden="true" className="h-2 w-2 rounded-full bg-urgent motion-safe:animate-pulse" />
    {children}
  </p>
);

const big = "text-[21px] tabular-nums";

function Sound({ phase, seconds }: { readonly phase: Phase; readonly seconds: number }) {
  if (phase.at === "recording")
    return <Counting going={phase.going} since={phase.since} seconds={seconds} />;
  if (phase.at === "taken" || phase.at === "sending")
    return (
      <>
        <p className={big}>{clocked(phase.take.seconds)}</p>
        {/* biome-ignore lint/a11y/useMediaCaption: what the person just recorded has no captions */}
        <audio
          controls
          controlsList="nodownload noplaybackrate"
          src={phase.url}
          aria-label={t("recordHear")}
          className="h-9 w-full dark:[color-scheme:dark]"
        />
      </>
    );
  return (
    <>
      <p className={`${big} text-faint`}>{clocked(0)}</p>
      <p className="text-[11.5px] text-faint">{fill("recordLongest", clocked(seconds))}</p>
    </>
  );
}

function Counting({
  going,
  since,
  seconds,
}: {
  readonly going: Going;
  readonly since: number;
  readonly seconds: number;
}) {
  const [{ passed, loud }, setNow] = useState({ passed: 0, loud: 0 });
  useEffect(() => {
    const look = setInterval(() => {
      const passed = Math.min(seconds, (performance.now() - since) / 1000);
      setNow({ passed, loud: going.level() });
    }, LOOKS_EVERY_MS);
    return () => clearInterval(look);
  }, [going, since, seconds]);
  return (
    <>
      <Lit>{t("recordGoing")}</Lit>
      <p className={big}>{clocked(passed)}</p>
      <div aria-hidden="true" className="h-1.5 w-full overflow-hidden rounded-full bg-hover">
        <div className="h-full rounded-full bg-urgent" style={{ width: `${loud * 100}%` }} />
      </div>
    </>
  );
}

const picture = "min-h-0 w-full flex-1 rounded-[10px] bg-hover object-contain";

function Photo({
  phase,
  film,
}: {
  readonly phase: Phase;
  readonly film: React.RefObject<HTMLVideoElement | null>;
}) {
  const stream = phase.at === "camera" ? phase.stream : undefined;
  useEffect(() => {
    if (film.current && stream) film.current.srcObject = stream;
  }, [film, stream]);
  if (stream)
    return (
      <>
        <Lit>{t("recordCameraOn")}</Lit>
        <video ref={film} autoPlay muted playsInline className={picture} />
      </>
    );
  if (phase.at === "taken" || phase.at === "sending")
    return <img src={phase.url} alt={t("recordPhotoAlt")} className={picture} />;
  return <div className={picture} />;
}
