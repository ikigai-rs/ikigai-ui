// Optional keyboard paths written by testkit::keyboard. A missing file keeps an axe-only
// site working. A present but broken plan must never turn into a passing check.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { expect } from "@playwright/test";

function fields(value, allowed, where) {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new Error(`${where}: expected an object`);
  }
  for (const key of Object.keys(value)) {
    if (!allowed.includes(key)) throw new Error(`${where}: unknown field ${key}`);
  }
}

function words(value) {
  return typeof value === "string" && value.trim() !== "";
}

export async function readTasks(dir, pages) {
  let data;
  try {
    data = await readFile(join(dir, "_keyboard.json"), "utf8");
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const tasks = JSON.parse(data);
  if (!Array.isArray(tasks) || !tasks.length) throw new Error("expected at least one task");
  for (const [i, task] of tasks.entries()) {
    const where = `task ${i + 1}`;
    fields(task, ["name", "page", "script", "steps"], where);
    if (!words(task.name)) throw new Error(`${where}: expected a name`);
    if (!pages.includes(task.page)) throw new Error(`${where}: expected an HTML page in the site`);
    if (typeof task.script !== "boolean") throw new Error(`${where}: script must be true or false`);
    if (!Array.isArray(task.steps) || !task.steps.length) throw new Error(`${where}: expected steps`);
    for (const [j, step] of task.steps.entries()) {
      const at = `${where}, step ${j + 1}`;
      fields(step, ["key", "focus", "text", "within"], at);
      if (!words(step.key)) throw new Error(`${at}: expected a key`);
      for (const field of ["focus", "text", "within"]) {
        if (field in step && !words(step[field])) throw new Error(`${at}: empty or invalid ${field}`);
      }
      if (step.within && !step.text) throw new Error(`${at}: within requires text`);
    }
    if (!task.steps.some((step) => step.focus || step.text)) {
      throw new Error(`${where}: expected a focus or text check`);
    }
  }
  return tasks;
}

// Never call locator.press() here. It would focus the target before sending the key,
// hiding a broken tab order. Let Playwright wait for changes like an asynchronous swap.
export async function runTask(browser, base, task) {
  const context = await browser.newContext({ javaScriptEnabled: task.script, serviceWorkers: "block" });
  try {
    await context.route("**/*", (route) =>
      new URL(route.request().url()).origin === base ? route.continue() : route.abort(),
    );
    const page = await context.newPage();
    const path = task.page.split("/").map(encodeURIComponent).join("/");
    const response = await page.goto(base + path);
    if (!response.ok()) throw new Error(`page answered ${response.status()}`);
    for (const [i, step] of task.steps.entries()) {
      try {
        await page.keyboard.press(step.key);
        if (step.focus) await expect(page.locator("css=" + step.focus)).toBeFocused();
        if (step.text) {
          const target = page.locator("css=" + (step.within || "body"));
          await expect(target).toBeVisible();
          await expect(target).toContainText(step.text, { useInnerText: true });
        }
      } catch (error) {
        throw new Error(`step ${i + 1} (${step.key}): ${error.message}`);
      }
    }
  } finally {
    await context.close();
  }
}
