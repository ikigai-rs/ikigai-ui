// A form submission confirmed by a passkey (ledger #5654), in Chromium: the shell's script
// against a small stub host that follows docs/design/passkey-form.md and verifies the assertion
// itself (ECDSA P-256 over authenticatorData || SHA-256(clientDataJSON)), with Chromium's
// virtual authenticator. The endings a virtual authenticator cannot produce on demand (cancel,
// no passkey, no WebAuthn, a dialog left open) replace navigator.credentials.get for that page.
// Needs no demo door: the spec serves its own page on localhost, a secure context. A second
// server on 127.0.0.1, another origin, stands for "elsewhere": a redirect to it must reach it with
// nothing. The stub host binds each challenge to the address written (`passkey-action`) and
// checks If-Match, answering a 412 that shows both versions (round two, ledger #5654).
import { test, expect } from "@playwright/test";
import { createServer } from "node:http";
import { readFileSync } from "node:fs";
import { createHash, generateKeyPairSync, randomBytes, verify } from "node:crypto";

const SHELL = readFileSync(new URL("../assets/shell.js", import.meta.url));
const HTMX = readFileSync(new URL("../vendor/htmx-2.0.4.min.js", import.meta.url));

const b64url = (buf) => Buffer.from(buf).toString("base64url");
const unb64url = (s) => (/^[A-Za-z0-9_-]*$/.test(s) ? Buffer.from(s, "base64url") : null);

const { privateKey, publicKey } = generateKeyPairSync("ec", { namedCurve: "P-256" });
const credentialId = randomBytes(16);
const FIELDS = ["passkey-id", "passkey-client-data", "passkey-authenticator-data", "passkey-signature", "passkey-user-handle"];

function page(confirm) {
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Passkey</title>
<script src="/htmx.js"></script><script src="/shell.js"></script></head><body><main>
<form id="ui-n" class="ui-form" method="post" action="/save" data-ui-passkey="${confirm}" aria-labelledby="ui-n-label" aria-describedby="ui-n-passkey"><h3 id="ui-n-label">Host name</h3><p class="ui-hint" id="ui-n-passkey">Saving asks for your passkey, so that each change is confirmed by you. Only this page's script can ask your browser for a passkey: with script turned off, saving is refused.</p>
<label for="name">Name</label> <input id="name" name="name" value="cedar"><input type="hidden" name="if-match" value="&quot;v1&quot;">
<button type="submit">Save</button></form></main><div id="status" role="status"></div></body></html>`;
}

let server, base, host, elsewhere, away;
function resetHost() {
  host = { issued: new Map(), challenges: 0, submits: [], stored: null, challengeStatus: 200, submitStatus: 200,
    challengeMove: null, submitMove: null, submitMode: "answer", signins: 0, elsewhere: 0,
    current: { name: "cedar", version: '"v1"' } };
}
const esc = (t) => t.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
// The stub's 412: both versions, the person's kept in the field, a new If-Match, "Use my version".
function conflict(entered) {
  return `<p data-ui-said>Not saved: someone else saved the name “${esc(host.current.name)}” since you opened this. Your version is still in the form: Use my version saves it over theirs.</p>
<form id="ui-n" class="ui-form" method="post" action="/save" data-ui-passkey="/challenge" aria-labelledby="ui-n-label" aria-describedby="ui-n-passkey"><h3 id="ui-n-label">Host name</h3><p class="ui-hint" id="ui-n-passkey">Saving asks for your passkey, so that each change is confirmed by you. Only this page's script can ask your browser for a passkey: with script turned off, saving is refused.</p>
<p>Latest version: ${esc(host.current.name)}</p>
<label for="name">Name</label> <input id="name" name="name" value="${esc(entered)}"><input type="hidden" name="if-match" value="${esc(host.current.version)}">
<button type="submit">Use my version</button></form>`;
}
function read(req) {
  return new Promise((resolve) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => resolve(Buffer.concat(chunks).toString()));
  });
}
const own = (body) => [...new URLSearchParams(body)].filter(([k]) => !k.startsWith("passkey-"));
function refuse(res, why) {
  res.writeHead(403, { "content-type": "text/plain" });
  res.end(why);
}
async function submit(req, res, path) {
  const body = await read(req);
  host.submits.push(body);
  if (host.submitMove) return res.writeHead(host.submitMove.status, { location: host.submitMove.location }).end();
  if (host.submitMode === "drop") return req.socket.destroy();
  if (host.submitMode === "break") {
    res.writeHead(200, { "content-type": "text/html", "content-length": "4096" });
    res.write("<p data-ui-said>Saved the ho");
    return setTimeout(() => req.socket.destroy(), 50);
  }
  if (host.submitStatus !== 200) return res.writeHead(host.submitStatus).end();
  const got = new URLSearchParams(body);
  const a = FIELDS.map((f) => got.get(f));
  if (a.some((v) => v === null)) return refuse(res, "no assertion");
  const [id, client, auth, signature] = a.map(unb64url);
  if (!id || !client || !auth || !signature) return refuse(res, "not base64url");
  const challenge = JSON.parse(client.toString()).challenge;
  const issued = host.issued.get(challenge);
  host.issued.delete(challenge);
  if (!issued) return refuse(res, "not issued, or used");
  if (Date.now() - issued.at > 120000) return refuse(res, "expired");
  if (issued.action !== path) return refuse(res, "issued for another address");
  if (JSON.stringify(own(body)) !== JSON.stringify(own(issued.body))) return refuse(res, "fields differ");
  const signed = Buffer.concat([auth, createHash("sha256").update(client).digest()]);
  if (!id.equals(credentialId) || !verify("sha256", signed, publicKey, signature)) return refuse(res, "does not verify");
  const entered = Object.fromEntries(own(body));
  if (entered["if-match"] !== host.current.version) {
    res.writeHead(412, { "content-type": "text/html" });
    return res.end(conflict(entered.name));
  }
  host.stored = entered;
  res.writeHead(200, { "content-type": "text/html" });
  res.end('<p data-ui-said>Saved the host name.</p>');
}

test.beforeAll(async () => {
  server = createServer(async (req, res) => {
    const url = new URL(req.url, "http://localhost");
    if (url.pathname === "/shell.js") return res.writeHead(200, { "content-type": "text/javascript" }).end(SHELL);
    if (url.pathname === "/htmx.js") return res.writeHead(200, { "content-type": "text/javascript" }).end(HTMX);
    if (url.pathname === "/form") return res.writeHead(200, { "content-type": "text/html" }).end(page(url.searchParams.get("confirm") || "/challenge"));
    if (url.pathname === "/signin") { host.signins += 1; return res.writeHead(200, { "content-type": "text/html" }).end("<p>Sign in</p>"); }
    if (url.pathname === "/challenge" && req.method === "POST") {
      const body = await read(req);
      host.challenges += 1;
      if (host.challengeMove) return res.writeHead(host.challengeMove.status, { location: host.challengeMove.location }).end();
      if (host.challengeStatus !== 200) return res.writeHead(host.challengeStatus).end();
      const action = new URLSearchParams(body).get("passkey-action");
      if (!action) return res.writeHead(400).end("no passkey-action");
      const challenge = b64url(createHash("sha256").update(randomBytes(16)).update(action).update("\0").update(body).digest());
      host.issued.set(challenge, { body, action, at: Date.now() });
      res.writeHead(200, { "content-type": "application/json" });
      return res.end(JSON.stringify({ publicKey: { challenge, rpId: "localhost", timeout: 120000, userVerification: "required",
        allowCredentials: [{ type: "public-key", id: b64url(credentialId) }] } }));
    }
    if ((url.pathname === "/save" || url.pathname === "/other") && req.method === "POST") return submit(req, res, url.pathname);
    res.writeHead(404).end();
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  base = `http://localhost:${server.address().port}`;
  elsewhere = createServer((req, res) => { host.elsewhere += 1; req.resume(); res.writeHead(200).end("elsewhere"); });
  await new Promise((resolve) => elsewhere.listen(0, "127.0.0.1", resolve));
  away = `http://127.0.0.1:${elsewhere.address().port}`;
});
test.afterAll(async () => {
  for (const s of [server, elsewhere]) { s.closeAllConnections(); await new Promise((r) => s.close(r)); }
});
test.beforeEach(() => resetHost());

async function authenticator(page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  const { authenticatorId } = await cdp.send("WebAuthn.addVirtualAuthenticator", { options: {
    protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true,
    isUserVerified: true, automaticPresenceSimulation: true } });
  await cdp.send("WebAuthn.addCredential", { authenticatorId, credential: {
    credentialId: credentialId.toString("base64"), isResidentCredential: false, rpId: "localhost",
    privateKey: privateKey.export({ format: "der", type: "pkcs8" }).toString("base64"), signCount: 0 } });
}

const status = (page) => page.locator("#status");
const save = (page) => page.getByRole("button", { name: "Save" });
// Exact: "Name" alone would also match the form, whose name is "Host name".
const nameField = (page) => page.getByLabel("Name", { exact: true });

async function pressSave(page) {
  await save(page).focus();
  await page.keyboard.press("Enter");
}

test("a save confirmed by a passkey is sent once, verified by the host, and said", async ({ page }) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await authenticator(page);
  await page.goto(base + "/form");
  await nameField(page).fill("kitchen");
  await pressSave(page);
  await expect(status(page)).toHaveText("Host name: Saved the host name.");
  expect(host.challenges).toBe(1);
  expect(host.submits.length).toBe(1);
  expect(host.stored).toEqual({ name: "kitchen", "if-match": '"v1"' });
  for (const f of FIELDS) expect(new URLSearchParams(host.submits[0]).has(f)).toBe(true);
  // The address is named at the challenge, and not sent again with the assertion.
  expect(new URLSearchParams(host.submits[0]).has("passkey-action")).toBe(false);
  await expect(save(page)).toBeFocused();
  // Never in the address.
  expect(page.url()).toBe(base + "/form");
  expect(errors).toEqual([]);
});

test("a refused submission is said once, keeps the form, and is never resent", async ({ page }) => {
  await authenticator(page);
  for (const [code, said] of [
    [403, "Host name: Nothing was saved: the site refused it. Your passkey did not confirm this change, or you may not make it."],
    [409, "Host name: Nothing was saved: this was changed somewhere else since you opened it. Reload the page to see the latest, then save again."],
    [412, "Host name: Nothing was saved: what you edited is no longer the latest version. Reload the page to see the latest, then save again."],
  ]) {
    resetHost();
    host.submitStatus = code;
    await page.goto(base + "/form");
    await nameField(page).fill("kitchen");
    await pressSave(page);
    await expect(status(page)).toHaveText(said);
    await expect(nameField(page)).toHaveValue("kitchen");
    await expect(save(page)).toBeFocused();
    await page.waitForTimeout(500);
    expect(host.submits.length).toBe(1);
    // A retry asks for a new challenge and a new assertion.
    host.submitStatus = 200;
    await pressSave(page);
    await expect(status(page)).toHaveText("Host name: Saved the host name.");
    expect(host.challenges).toBe(2);
    const [first, second] = host.submits.map((b) => new URLSearchParams(b).get("passkey-signature"));
    expect(first).not.toBe(second);
  }
});

test("the host refuses a submission with a used challenge", async ({ page }) => {
  await authenticator(page);
  await page.goto(base + "/form");
  await pressSave(page);
  await expect(status(page)).toHaveText("Host name: Saved the host name.");
  // The same assertion again, as a replay would send it.
  const replay = await page.request.post(base + "/save", { data: host.submits[0], headers: { "content-type": "application/x-www-form-urlencoded" } });
  expect(replay.status()).toBe(403);
  expect(await replay.text()).toBe("not issued, or used");
});

test("a refused challenge is said, and no passkey is asked for", async ({ page }) => {
  host.challengeStatus = 403;
  await page.addInitScript(() => { navigator.credentials.get = () => { window.__asked = true; return Promise.reject(new Error("no")); }; });
  await page.goto(base + "/form");
  await pressSave(page);
  await expect(status(page)).toHaveText("Host name: Nothing was saved: the site would not start the passkey check (status 403).");
  expect(await page.evaluate(() => window.__asked || false)).toBe(false);
  expect(host.submits.length).toBe(0);
  await expect(save(page)).toBeFocused();
});

for (const [name, error, said] of [
  ["canceled", "NotAllowedError", "Nothing was saved: the passkey request was canceled, or no passkey was chosen."],
  ["no passkey available", "InvalidStateError", "Nothing was saved: no passkey for this site is available on this device."],
  ["not supported", "NotSupportedError", "Nothing was saved: this browser cannot use passkeys."],
]) {
  test(`the ending "${name}" is said once and nothing is sent`, async ({ page }) => {
    await page.addInitScript((error) => {
      navigator.credentials.get = () => Promise.reject(new DOMException("stub", error));
    }, error);
    await page.goto(base + "/form");
    await nameField(page).fill("kitchen");
    await pressSave(page);
    await expect(status(page)).toHaveText("Host name: " + said);
    await expect(nameField(page)).toHaveValue("kitchen");
    await expect(save(page)).toBeFocused();
    expect(host.submits.length).toBe(0);
  });
}

test("a timed-out dialog says so", async ({ page }) => {
  // A host's short timeout, reached: the browser reports NotAllowedError at it.
  await page.addInitScript(() => {
    navigator.credentials.get = (o) => new Promise((_, reject) => setTimeout(() => reject(new DOMException("t", "NotAllowedError")), o.publicKey.timeout));
    const real = window.fetch;
    window.fetch = (url, init) => real(url, init).then((r) => String(url).endsWith("/challenge")
      ? r.json().then((j) => { j.publicKey.timeout = 1500; return new Response(JSON.stringify(j), { status: 200 }); })
      : r);
  });
  await page.goto(base + "/form");
  await pressSave(page);
  await expect(status(page)).toHaveText("Host name: Nothing was saved: the passkey request timed out. Save again to retry.");
  await expect(save(page)).toBeFocused();
});

test("a second press while the dialog is open starts nothing", async ({ page }) => {
  await page.addInitScript(() => { navigator.credentials.get = () => new Promise(() => {}); });
  await page.goto(base + "/form");
  await pressSave(page);
  await expect.poll(() => host.challenges).toBe(1);
  await page.keyboard.press("Enter");
  await save(page).click();
  await page.waitForTimeout(500);
  expect(host.challenges).toBe(1);
  expect(host.submits.length).toBe(0);
});

test("a field changed while the dialog is open is not sent under the assertion", async ({ page }) => {
  await authenticator(page);
  await page.addInitScript(() => {
    const real = navigator.credentials.get.bind(navigator.credentials);
    navigator.credentials.get = (o) => new Promise((resolve) => { window.__release = () => resolve(real(o)); });
  });
  await page.goto(base + "/form");
  await pressSave(page);
  await page.waitForFunction(() => typeof window.__release === "function");
  await nameField(page).fill("changed");
  await page.evaluate(() => window.__release());
  await expect(status(page)).toHaveText("Host name: Nothing was saved: the form changed while your passkey was asked for. Check it and save again.");
  await expect(nameField(page)).toHaveValue("changed");
  await expect(save(page)).toBeFocused();
  expect(host.submits.length).toBe(0);
});

test("a challenge address off the page's origin is refused before anything is sent", async ({ page }) => {
  for (const confirm of ["//elsewhere.example/challenge", "https://elsewhere.example/challenge"]) {
    resetHost();
    const sent = [];
    page.on("request", (r) => { if (r.method() === "POST") sent.push(r.url()); });
    await page.goto(base + "/form?confirm=" + encodeURIComponent(confirm));
    await pressSave(page);
    await expect(status(page)).toHaveText("Host name: Nothing was saved: this form's passkey check is not on this site, and this page sends it nowhere else.");
    expect(sent).toEqual([]);
  }
});

test.describe("with script off", () => {
  test.use({ javaScriptEnabled: false });
  test("the form says saving needs script, and the host refuses its submission", async ({ page }) => {
    await page.goto(base + "/form");
    await expect(page.locator("#ui-n-passkey")).toContainText("with script turned off, saving is refused");
    await save(page).click();
    await expect(page.locator("body")).toHaveText("no assertion");
    expect(host.submits.length).toBe(1);
    expect(host.stored).toBe(null);
  });
});

// --- round two (ledger #5654) ------------------------------------------------------------------

test("a challenge issued for one address is refused at another with the same fields", async ({ page }) => {
  await authenticator(page);
  let captured = null;
  await page.route(base + "/save", (route) => { captured = route.request().postData(); return route.abort(); });
  await page.goto(base + "/form");
  await pressSave(page);
  await expect.poll(() => captured).not.toBe(null);
  const at = (path) => page.request.post(base + path, { data: captured, headers: { "content-type": "application/x-www-form-urlencoded" } });
  const other = await at("/other");
  expect(other.status()).toBe(403);
  expect(await other.text()).toBe("issued for another address");
  expect(host.stored).toBe(null);
});

for (const step of ["challenge", "submit"]) {
  test(`a 303 at the ${step} step is not followed and is not said as saved`, async ({ page }) => {
    await authenticator(page);
    host[step + "Move"] = { status: 303, location: "/signin" };
    await page.goto(base + "/form");
    await nameField(page).fill("kitchen");
    await pressSave(page);
    await expect(status(page)).toHaveText(step === "challenge"
      ? "Host name: Nothing was saved: the site sent this page to another address instead of starting the passkey check. You may need to sign in again."
      : "Host name: Nothing was confirmed as saved: the site sent this page to another address instead of answering. You may need to sign in again; reload the page to check.");
    await expect(nameField(page)).toHaveValue("kitchen");
    await expect(save(page)).toBeFocused();
    await page.waitForTimeout(300);
    expect(host.signins).toBe(0);
    expect(host.submits.length).toBe(step === "challenge" ? 0 : 1);
  });

  test(`a 307 to another origin at the ${step} step receives nothing`, async ({ page }) => {
    await authenticator(page);
    host[step + "Move"] = { status: 307, location: away + "/take" };
    await page.goto(base + "/form");
    await pressSave(page);
    await expect(status(page)).toContainText(step === "challenge" ? "Nothing was saved: the site sent this page" : "Nothing was confirmed as saved");
    await page.waitForTimeout(300);
    expect(host.elsewhere).toBe(0);
  });
}

for (const [name, set, said] of [
  ["a 502", (h) => { h.submitStatus = 502; }, "It is not known whether this was saved: the site had an error (status 502). Reload the page to check."],
  ["a lost connection", (h) => { h.submitMode = "drop"; }, "It is not known whether this was saved: the connection was lost before the site answered. Reload the page to check."],
  ["an answer that breaks off", (h) => { h.submitMode = "break"; }, "It is not known whether this was saved: the site's answer broke off. Reload the page to check."],
]) {
  test(`after the assertion is sent, ${name} is said as not known`, async ({ page }) => {
    await authenticator(page);
    set(host);
    const sent = [];
    page.on("request", (r) => { if (r.method() === "POST" && r.url() === base + "/save") sent.push(r.url()); });
    await page.goto(base + "/form");
    await nameField(page).fill("kitchen");
    await pressSave(page);
    await expect(status(page)).toHaveText("Host name: " + said);
    await expect(nameField(page)).toHaveValue("kitchen");
    await expect(save(page)).toBeFocused();
    // The shell sends once. On a connection dropped before any answer, Chromium's own transport
    // may resend the same body on a new connection (seen in CI: three bodies for one request),
    // which no fetch option turns off; the contract makes the host answer such a resend.
    expect(sent.length).toBe(1);
    expect(host.submits.length).toBeGreaterThanOrEqual(1);
    if (name !== "a lost connection") expect(host.submits.length).toBe(1);
    expect(host.stored).toBe(null);
  });
}

test("a 412 that brings both versions speaks, and the save after it asks for a new assertion", async ({ page }) => {
  await authenticator(page);
  await page.goto(base + "/form");
  // Someone else saves while the form is open.
  host.current = { name: "oak", version: '"v2"' };
  await nameField(page).fill("kitchen");
  await pressSave(page);
  await expect(status(page)).toHaveText("Host name: Not saved: someone else saved the name “oak” since you opened this. Your version is still in the form: Use my version saves it over theirs.");
  await expect(page.getByText("Latest version: oak")).toBeVisible();
  await expect(nameField(page)).toHaveValue("kitchen");
  const mine = page.getByRole("button", { name: "Use my version" });
  await expect(mine).toBeFocused();
  expect(host.stored).toBe(null);
  await page.keyboard.press("Enter");
  await expect(status(page)).toHaveText("Host name: Saved the host name.");
  expect(host.stored).toEqual({ name: "kitchen", "if-match": '"v2"' });
  expect(host.challenges).toBe(2);
  const [first, second] = host.submits.map((b) => new URLSearchParams(b).get("passkey-signature"));
  expect(first).not.toBe(second);
});
