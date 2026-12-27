import type { Fetched } from "tisty-api";
import type { Trouble } from "./state.ts";

export interface Pull {
  readonly number: number;
  readonly title: string;
  readonly url: string;
}

export type Answer =
  { readonly pulls: readonly Pull[] } | { readonly trouble: Trouble; readonly waitMs?: number };

interface Said {
  readonly data?: {
    readonly repository?: {
      readonly pullRequests?: { readonly nodes?: readonly unknown[] };
    } | null;
  };
  readonly errors?: readonly { readonly type?: string; readonly message?: string }[];
}

const RATE_LIMIT = /rate.limit/i;

function read(text: string): Said | null {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

function limited(headers: Fetched["headers"]): Answer {
  const seconds = Number(headers["retry-after"]);
  return seconds > 0 ? { trouble: "limit", waitMs: seconds * 1000 } : { trouble: "limit" };
}

const isPull = (one: unknown): one is Pull => {
  const { number, title, url } = (one ?? {}) as Partial<Record<keyof Pull, unknown>>;
  return (
    typeof number === "number" &&
    typeof title === "string" &&
    typeof url === "string" &&
    url.startsWith("https://github.com/")
  );
};

/** What GitHub said: its pull requests, or what went wrong. Its own words stay here. */
export function answerOf({ status, headers, body }: Fetched): Answer {
  if (
    status === 429 ||
    (status === 403 && ("retry-after" in headers || RATE_LIMIT.test(body.text)))
  )
    return limited(headers);
  if (status === 401 || status === 403) return { trouble: "token" };
  const said = status === 200 ? read(body.text) : null;
  // GitHub also answers 200 when it has something to refuse.
  const errors = said?.errors ?? [];
  if (errors.some(({ type = "", message = "" }) => RATE_LIMIT.test(`${type} ${message}`)))
    return limited(headers);
  const repository = said?.data?.repository;
  if (repository === null) return { trouble: "missing" };
  const nodes = repository?.pullRequests?.nodes;
  return nodes ? { pulls: nodes.filter(isPull) } : { trouble: "odd" };
}

/** The title of its task. Tisty takes one line, with no control characters. */
export const titleOf = ({ number, title }: Pull): string =>
  `${title.replace(/\p{Cc}+/gu, " ")} (#${number})`;
