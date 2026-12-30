import type { RecordKind, RecordTrouble } from "./api/recording";

// What another computer can play too comes first.
const FORMS = ["audio/mp4;codecs=mp4a.40.2", "audio/webm;codecs=opus", "audio/webm"];
// Clear for a voice; Windows makes no AAC under some 100,000, which still keeps an hour under `LARGEST`.
const BITS_A_SECOND = 64_000;
const PIECE_MS = 1_000;
const QUALITY = 0.9;
const WIDE = { width: { ideal: 1920 }, height: { ideal: 1080 } };

export interface Take {
  readonly blob: Blob;
  readonly seconds: number;
}

export interface Going {
  stop(): void;
  /** Stops and keeps nothing. */
  drop(): void;
  /** How loud it is now, from 0 to 1. */
  level(): number;
}

export const lettingGo = (stream: MediaStream | undefined): void => {
  for (const track of stream?.getTracks() ?? []) track.stop();
};

export function troubleOf(error: unknown): RecordTrouble {
  const name = (error as { name?: unknown } | undefined)?.name;
  if (name === "NotAllowedError" || name === "SecurityError") return "barred";
  if (name === "NotFoundError" || name === "OverconstrainedError") return "absent";
  return "failed";
}

export async function listened(kind: RecordKind): Promise<MediaStream> {
  const { mediaDevices } = navigator;
  if (!mediaDevices) throw new DOMException("no devices", "NotFoundError");
  return mediaDevices.getUserMedia(kind === "sound" ? { audio: true } : { video: WIDE });
}

/** Records until it is stopped, the time runs out or the microphone goes away; `done` hears nothing if it is dropped. */
export function record(
  stream: MediaStream,
  seconds: number,
  done: (take: Take | undefined) => void,
): Going {
  const mimeType = FORMS.find((form) => MediaRecorder.isTypeSupported(form));
  const recorder = new MediaRecorder(stream, { mimeType, audioBitsPerSecond: BITS_A_SECOND });
  const pieces: Blob[] = [];
  const meter = metered(stream);
  const began = performance.now();
  let dropped = false;
  const stop = () => {
    if (recorder.state !== "inactive") recorder.stop();
  };
  const timer = setTimeout(stop, seconds * 1000);
  recorder.ondataavailable = ({ data }) => {
    if (data.size) pieces.push(data);
  };
  recorder.onstop = () => {
    clearTimeout(timer);
    meter.end();
    lettingGo(stream);
    if (dropped) return;
    const lasted = Math.min(seconds, (performance.now() - began) / 1000);
    const blob = new Blob(pieces, { type: recorder.mimeType });
    done(blob.size ? { blob, seconds: lasted } : undefined);
  };
  recorder.start(PIECE_MS);
  return {
    stop,
    drop: () => {
      dropped = true;
      stop();
      lettingGo(stream);
    },
    level: meter.level,
  };
}

function metered(stream: MediaStream) {
  const context = new AudioContext();
  const analyser = context.createAnalyser();
  analyser.fftSize = 512;
  context.createMediaStreamSource(stream).connect(analyser);
  const heard = new Float32Array(analyser.fftSize);
  return {
    level: () => {
      analyser.getFloatTimeDomainData(heard);
      const mean = heard.reduce((all, one) => all + one * one, 0) / heard.length;
      return Math.min(1, Math.sqrt(mean) * 4);
    },
    end: () => void context.close().catch(() => undefined),
  };
}

/** Drawn anew, so nothing the camera writes beside the picture goes with it. */
export async function shot(video: HTMLVideoElement): Promise<Blob> {
  const canvas = document.createElement("canvas");
  canvas.width = video.videoWidth;
  canvas.height = video.videoHeight;
  canvas.getContext("2d")?.drawImage(video, 0, 0);
  const blob = await new Promise<Blob | null>((done) => {
    canvas.toBlob(done, "image/jpeg", QUALITY);
  });
  if (!blob) throw new Error("the photo could not be drawn");
  return blob;
}

export const clocked = (seconds: number): string => {
  const whole = Math.floor(seconds);
  const [hours, minutes, left] = [
    Math.floor(whole / 3600),
    Math.floor(whole / 60) % 60,
    whole % 60,
  ];
  const two = (one: number) => String(one).padStart(2, "0");
  return hours ? `${hours}:${two(minutes)}:${two(left)}` : `${minutes}:${two(left)}`;
};
