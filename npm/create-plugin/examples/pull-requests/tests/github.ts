import type { Fetched } from "tisty-api";
import type { Pull } from "../src/core/answer.ts";

export const SETTINGS = { repository: "ana/garden", label: "review", token: true, list: "list-1" };

export const pull = (number: number, title: string): Pull => ({
  number,
  title,
  url: `https://github.com/ana/garden/pull/${number}`,
});

export const failing = (
  status: number,
  text = "",
  headers: Readonly<Record<string, string>> = {},
): Fetched => ({
  status,
  headers,
  body: { text, cut: false },
  content: null,
  next: null,
  veiled: 0,
});

export const says = (pulls: readonly unknown[]): Fetched =>
  failing(200, JSON.stringify({ data: { repository: { pullRequests: { nodes: pulls } } } }));
