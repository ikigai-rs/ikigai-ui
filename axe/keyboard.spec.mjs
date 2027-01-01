// Contract tests for the same checker a host runs, including failures that must reach CI.
import { spawnSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { test, expect } from "@playwright/test";
import { readTasks } from "./keyboard.mjs";

let dir;
test.beforeEach(async () => {
  dir = await mkdtemp(join(tmpdir(), "keyboard-"));
});
test.afterEach(async () => {
  await rm(dir, { recursive: true });
});

const task = {
  name: "Go back",
  page: "/index.html",
  script: false,
  steps: [{ key: "Tab", focus: "#first" }],
};
const write = (data) => writeFile(join(dir, "_keyboard.json"), JSON.stringify(data));

test("only an absent task file opts out", async () => {
  const read = () => readTasks(dir, [task.page]);
  expect(await read()).toEqual([]);
  await writeFile(join(dir, "_keyboard.json"), "[");
  await expect(read()).rejects.toThrow(SyntaxError);
  for (const plan of [
    [], {}, [null],
    [{ ...task, name: " " }],
    [{ ...task, script: "false" }],
    [{ ...task, page: "https://example.org/" }],
    [{ ...task, page: "/missing.html" }],
    [{ ...task, typo: true }],
    [{ ...task, steps: [] }],
    [{ ...task, steps: {} }],
  ]) {
    await write(plan);
    await expect(read()).rejects.toThrow();
  }
  for (const step of [
    null,
    { key: "Tab" },
    { focus: "#first" },
    { key: "Tab", focus: " " },
    { key: "Tab", text: 1 },
    { key: "Tab", within: "#first", focus: "#first" },
    { key: "Tab", focus: "#first", txt: "First" },
  ]) {
    await write([{ ...task, steps: [step] }]);
    await expect(read()).rejects.toThrow();
  }
});

test("real keys, isolated script modes and failing expectations reach the axe exit status", async () => {
  await writeFile(join(dir, "index.html"), `<!doctype html><html lang="en"><title>Test</title>
    <main><h1>Test</h1><button id="first">First</button><button id="second">Second</button>
    <p id="mode">Script off<span hidden>Secret</span></p><p>Secret</p></main><script src="/mode.js"></script></html>`);
  await writeFile(join(dir, "mode.js"), `
    document.querySelector("#mode").textContent = localStorage.seen || "Script on";
    localStorage.seen = "Reused context";`);
  const on = {
    ...task,
    script: true,
    steps: [
      { key: "Tab" },
      { key: "Tab", focus: "#second" },
      { key: "Shift+Tab", focus: "#first", within: "#mode", text: "Script on" },
    ],
  };
  await write([
    { ...task, name: "Wrong order", steps: [{ key: "Tab", focus: "#second" }] },
    // "Secret" is visible elsewhere and present but hidden inside #mode.
    { ...task, name: "Hidden", steps: [{ key: "Tab", within: "#mode", text: "Secret" }] },
    { ...task, name: "Bad key", steps: [{ key: "BogusKey", focus: "#first" }] },
    on,
    { ...on, name: "Fresh" },
    { ...task, steps: [{ key: "Tab", text: "Script off" }] },
  ]);
  const checker = fileURLToPath(new URL("./check.mjs", import.meta.url));
  const result = spawnSync(process.execPath, [checker, dir], { encoding: "utf8" });
  expect(result.status).toBe(1);
  expect(result.stderr).toContain("FAIL Wrong order (/index.html, script off): step 1 (Tab)");
  expect(result.stderr).toContain("FAIL Hidden (/index.html, script off): step 1 (Tab)");
  expect(result.stderr).toContain("FAIL Bad key (/index.html, script off): step 1 (BogusKey)");
  expect(result.stdout).toContain("6 keyboard task(s), 3 failure(s)");
});
