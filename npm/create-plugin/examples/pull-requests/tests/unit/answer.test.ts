import assert from "node:assert/strict";
import { test } from "node:test";
import { answerOf, titleOf } from "../../src/core/answer.ts";
import { failing, pull, says } from "../github.ts";

const refusal = (errors: object[], data?: object) => failing(200, JSON.stringify({ data, errors }));

test("the pull requests GitHub lists are read", () => {
  const pulls = [pull(1, "Fix the gate"), pull(2, "Paint the fence")];
  assert.deepEqual(answerOf(says(pulls)), { pulls });
});

test("what is no pull request, or is not on GitHub, is left out", () => {
  const good = pull(1, "Fix the gate");
  const odd = [
    null,
    {},
    { ...good, number: "2" },
    { ...good, title: 2 },
    { ...good, url: "https://example.com/pull/2" },
    { ...good, url: "http://github.com/ana/garden/pull/2" },
  ];
  assert.deepEqual(answerOf(says([...odd, good])), { pulls: [good] });
});

test("a token GitHub does not take is told as such", () => {
  for (const status of [401, 403])
    assert.deepEqual(answerOf(failing(status, "Bad credentials")), { trouble: "token" });
});

test("a limit is told apart from a refused token", () => {
  for (const said of [
    failing(429),
    failing(403, "You have exceeded a secondary rate limit."),
    refusal([{ type: "RATE_LIMITED", message: "slow down" }]),
  ])
    assert.deepEqual(answerOf(said), { trouble: "limit" });
});

test("the wait GitHub asks for is in retry-after, in seconds", () => {
  const limit = { trouble: "limit", waitMs: 90_000 };
  assert.deepEqual(answerOf(failing(403, "", { "retry-after": "90" })), limit);
  assert.deepEqual(answerOf(failing(429, "", { "retry-after": "90" })), limit);
  assert.deepEqual(answerOf(failing(429, "", { "retry-after": "Wed, 21 Oct 2026" })), {
    trouble: "limit",
  });
});

test("a repository GitHub does not find is told as missing", () => {
  const said = refusal([{ type: "NOT_FOUND" }], { repository: null });
  assert.deepEqual(answerOf(said), { trouble: "missing" });
});

test("an answer nobody can make sense of is told as odd", () => {
  for (const said of [
    failing(200, "{broken"),
    failing(502, "Bad gateway"),
    refusal([{ message: "Something went wrong" }]),
  ])
    assert.deepEqual(answerOf(said), { trouble: "odd" });
});

test("a pull request about a rate limit is not a limit", () => {
  const pulls = [pull(4, "Fix the rate limit")];
  assert.deepEqual(answerOf(says(pulls)), { pulls });
});

test("the title of a task is one line with the number", () => {
  assert.equal(titleOf(pull(3, "Fix\r\n\tthe\u0000gate")), "Fix the gate (#3)");
});
