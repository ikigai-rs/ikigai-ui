// Host fetch integration through a real loopback proxy, under the door's strict CSP.
import { test, expect } from "@playwright/test";
import { createServer, request } from "node:http";

const upstream = new URL(process.env.DEMO_BASE);
let server, base, received;
test.beforeAll(async () => {
  received = [];
  server = createServer((req, res) => {
    received.push({ url: req.url, method: req.method, header: req.headers["x-host-proof"] });
    if (req.url === "/_host-hook.js") {
      res.writeHead(200, { "content-type": "text/javascript" });
      return res.end(`window.ikigaiUiFetch = async function (url, init) {
        await Promise.resolve();
        const entry = {url: String(url), method: init.method || 'GET', credentials: init.credentials, keepalive: init.keepalive, accept: init.headers && init.headers.Accept, hx: init.headers && init.headers['HX-Request'], body: init.body && String(init.body)};
        (window.__requests ||= []).push(entry);
        sessionStorage.setItem('hook-calls', JSON.stringify([...JSON.parse(sessionStorage.getItem('hook-calls') || '[]'), entry]));
        const headers = new Headers(init.headers); headers.set('X-Host-Proof', 'proof');
        return window.fetch(url, {...init, headers});
      };`);
    }
    if (req.url === "/_host-session") {
      res.writeHead(200, { "content-type": "application/json" });
      return res.end('{}');
    }
    const proxy = request(new URL(req.url, upstream), { method: req.method, headers: { ...req.headers, host: upstream.host } }, (response) => {
      const chunks = [];
      response.on("data", (chunk) => chunks.push(chunk));
      response.on("end", () => {
        let body = Buffer.concat(chunks);
        const headers = { ...response.headers };
        if ((headers["content-type"] || "").includes("text/html") && body.includes(Buffer.from("<head>"))) {
          body = Buffer.from(body.toString().replace('</head>', '<meta name="ikigai-ui-session" content="/_host-session"><script src="/_host-hook.js"></script></head>'));
          delete headers["content-length"];
        }
        res.writeHead(response.statusCode, headers);
        res.end(body);
      });
    });
    proxy.on("error", () => res.writeHead(502).end());
    req.pipe(proxy);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});
test.afterAll(async () => { server.closeAllConnections(); await new Promise((resolve) => server.close(resolve)); });

const workspace = 'urn:iki:ui:workspace:person:urn:person:demo:name:contacts';
const selection = 'urn:iki:ui:workspace:person:urn:person:demo:name:selection';
const sink = (name) => '/resolution/iri/' + encodeURIComponent(workspace + ':' + name);
test.beforeEach(async ({ request }) => {
  await request.post(new URL('/resolution/iri/' + encodeURIComponent(workspace + ':revert'), upstream).href, { form: { 'to-version': '1' } });
  received.length = 0;
});
test.afterAll(async ({ request }) => {
  await request.post(new URL('/resolution/iri/' + encodeURIComponent(workspace + ':revert'), upstream).href, { form: { 'to-version': '1' } });
});

test('external async hook signs session, edit, rebuild, revert and copy requests', async ({ page }) => {
  await page.goto(base + '/workspace/' + workspace);
  await expect.poll(() => received.some((r) => r.url === '/_host-session' && r.header === 'proof')).toBe(true);
  await page.locator('#pane-list > form.ui-pane-toggle > button[aria-expanded]').click();
  await expect(page.locator('#pane-list')).toHaveAttribute('data-ui-collapsed', 'true');
  const revert = page.locator('form:has(input[name="to-version"]) button');
  await revert.click();
  await expect(page.locator('#pane-list')).toHaveAttribute('data-ui-collapsed', 'false');
  const calls = await page.evaluate(() => window.__requests);
  expect(calls.filter((c) => c.method === 'POST').map((c) => new URL(c.url).pathname)).toEqual([sink('edit'), sink('revert')]);
  for (const call of calls.filter((c) => c.method === 'POST')) {
    expect(call).toMatchObject({ credentials: 'same-origin', keepalive: false, hx: 'true' });
    expect(call.body).toContain('if-version=');
  }
  expect(calls).toContainEqual(expect.objectContaining({ url: base + '/workspace/' + workspace, method: 'GET', credentials: 'same-origin' }));
  expect(calls).toContainEqual(expect.objectContaining({ url: '/_host-session', method: 'GET', credentials: 'same-origin', accept: 'application/json' }));
  await page.getByRole('button', { name: 'Save as a new workspace', exact: true }).click();
  await expect.poll(() => received.some((r) => r.url === sink('copy') && r.header === 'proof')).toBe(true);
  const savedCalls = await page.evaluate(() => JSON.parse(sessionStorage.getItem('hook-calls')));
  const copy = savedCalls.find((c) => new URL(c.url, base).pathname === sink('copy'));
  expect(copy).toMatchObject({ method: 'POST', credentials: 'same-origin', keepalive: false, hx: 'true' });
  expect(copy.body).toContain('label=');
  for (const path of [sink('edit'), sink('revert'), '/workspace/' + workspace]) {
    expect(received.some((r) => r.url === path && r.header === 'proof'), path).toBe(true);
  }
});

test('selection HTML read reaches the server with the host header', async ({ page }) => {
  await page.goto(base + '/workspace/' + selection);
  await page.locator('#pane-parts a[data-ui-select="part"]').filter({ hasText: /^email/ }).click();
  await expect(page.locator('#pane-part')).toContainText('follows part: urn:iki:ui:example:graph:contact:email');
  const calls = await page.evaluate(() => window.__requests);
  expect(calls).toContainEqual(expect.objectContaining({ method: 'GET', credentials: 'same-origin', accept: 'text/html' }));
  expect(received.some((r) => r.url.includes('select.part=') && r.header === 'proof')).toBe(true);
});
