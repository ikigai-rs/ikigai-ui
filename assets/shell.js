// ikigai-ui's shell script (UI conventions D14): the one first-party script on a page.
//
// It is loaded in <head> WITHOUT defer, before htmx, so the theme is applied before the first
// paint. It touches only <html> while it runs; everything else waits for htmx's events, which
// bubble to `document`.
//
// It does thirteen things htmx does not (2 includes riding out a restart: a GET that gets a 502,
// 503 or 504 or no answer is sent again, with backoff, before it is shown; see 2a):
// 1. The theme (D12). `theme=` in the URL wins and is remembered; with none, a remembered choice
//    replaces the server's `auto`. A chooser is a real <select name="theme" data-ui-theme> in a
//    GET form (the shell renders one in every header), so it works with no script; with one, a
//    change applies at once, <html data-ui-script> hides the form's Apply button, and every
//    chooser on the page is kept showing the theme in force, a remembered one included. The
//    choice is kept in this browser's localStorage only: nothing here sends it anywhere.
// 2. Refusals and failures (D14). htmx does not swap a 4xx/5xx answer, so the answer's text is
//    shown, always with textContent and never parsed as markup. A control inside #main gets the
//    note where it is: in place of its own placeholder when it swaps into itself, otherwise right
//    after itself, replacing an earlier note rather than stacking. The note is plain text with no
//    role and an id; the control points at it with aria-describedby, a link removed when the
//    note is replaced or swapped away. Anything else goes to #status as an alert. A 403 marks
//    the control aria-disabled (and disables a button): an authority refusal is permanent for
//    this grant. Every other status leaves the control usable.
// 3. The one status region (D13). #status is the page's only live region: an in-place note's
//    sentence is said there too (politely, visually hidden, since the note is on screen),
//    prefixed with the control's accessible name. A request clears #status, except one made by
//    an element inside [data-ui-quiet]: badges, watchers and polls retry on their own, so their
//    requests and their failures are never messages. A form whose Sink answers a sentence
//    marked [data-ui-said][data-ui-keep] (a person's preferences, ledger #5203) is swapped for
//    its re-rendered self, the form of the same id read again from the page, so it shows what
//    is stored now; focus returns to the same control (by its place among the form's controls,
//    as a button has no id), and #status then says the sentence once, politely.
// 4. Focus after a swap (D13). A swap into #main moves focus to its first heading (or #main); a
//    swap that took the focused element gives focus to the element with the same id in the new
//    content, else to the swapped region, so a swap never leaves focus on <body> after taking it.
//    Focus already on <body> is a page nobody has focused, not focus lost: any other swap there
//    (a poll, a lazily loaded region, a live view) leaves it on <body> and the scroll where it
//    was (ledger #2899).
// 5. Live views (D9). With the door's push stream named in <head>
//    (<meta name="ikigai-ui-push" content="/_ikigai/push">, which ikigai_ui::Pages::push
//    writes), every element that declares what it shows with data-ui-push (whitespace-separated
//    paths, or empty for its own hx-get) is subscribed, one path= each, on ONE EventSource. A
//    `cut` sends "ikigai:cut" to the elements that declared one of its `paths`, and a `resync`
//    sends it to all of them, so a live view says hx-trigger="ikigai:cut" and htmx refetches
//    it. Cuts are coalesced per element to at most one refetch per second by default;
//    data-ui-push-rate sets the minimum interval in milliseconds (0 disables the limit).
//    It refetches the whole view. Its own requests are quiet, like [data-ui-quiet]'s, and focus is kept (4). A cut that
//    arrives while the element's request is in flight is not dropped: it is sent again once
//    that request settles. In flight is tracked on the element itself, from htmx:beforeSend to
//    htmx:afterRequest, not only by htmx's htmx-request class, which htmx puts on the
//    INDICATOR (so a view with hx-indicator elsewhere would look idle). After every swap the
//    declared paths are read again, and the stream is reopened only when they changed; a
//    reopened stream refetches every view once its `ready` arrives, because a cut between the
//    old stream closing and the new one listening was heard by nobody. (A new EventSource
//    cannot send Last-Event-ID, and the door answers one with a resync anyway: it keeps no
//    history.) A page back from the back-forward cache is a reopen too: its stream closed at
//    pagehide, so a cut made while it sat in the cache was heard by nobody. A stream the door
//    refuses (a 400 past its subscription bound) is said once in #status; a stream that is
//    only reconnecting says nothing. Nothing from the stream is parsed as markup.
// 6. Write that lapses (ledger #3822). With the host's session answer named in <head>, a control
//    marked data-ui-write is disabled, with a note saying why, once its `writeSeconds` is 0; a
//    workspace's structural controls are marked so then, with one note (ledger #3954).
// 7. Workspace tabs (ledger #3950): the ARIA tabs pattern over a [data-ui-tabs] tab list.
// 8. Workspace splitters (ledger #3951): a [data-ui-splitter] separator resized by any pointer,
//    live, and by the keyboard, saved as one `resize` edit through the workspace's "Layout" form.
// 9. Workspace rearrange (ledger #3952): a pane dragged by its heading onto one of five drop
//    targets, a tab dragged along its tab list, and the "Pane" menu's forms, each saved as one
//    `move` or `reorder` edit; the layout then rebuilt around the panes' own elements. The
//    menu's Collapse, Expand, Close and "Open in a new pane", and the "Add pane" form (ledger
//    #3953), are sent the same way; focus goes to the pane the Sink's answer links back to.
// 10. Keyboard movement between panes (ledger #3956): Alt+Shift+Arrow Right and Left move focus to
//    the next and the previous pane's heading, as the "Panes" list says.
// 11. Linked selection (ledger #3942): a page that arrives with a selection in its address
//    (`select.{role}=` on a workspace, `selected=` on a lensed page) says once, politely in
//    #status, how many of the selection each view holds, from each view's [data-ui-holds]
//    paragraph (its text says the same on screen, so with no script nothing is lost): "2
//    selected. Contacts holds 2 of them; Fields holds 1 of them." A view in a pane is named by
//    its pane; a pane is given only the roles it follows, so views given sets of different
//    sizes each say their own ("Fields holds 2 of its 2 selected"). Opening a page with only its saved selection says nothing, and neither does a
//    swap or a live refetch (D9); a page that arrives with its own sentence ([data-ui-announce])
//    keeps #status empty, so that sentence is heard once.
// 12. Workspace autosave (ledger #3954): one queue for every edit on the page (and "Save as"),
//    a bounded keepalive chain on leaving, a conflict shown as the latest layout, the first
//    change to a workspace marked [data-ui-shared] made in the viewer's own copy, copied FIRST,
//    and the toolbar's "Revert to version {m}".
// 13. Workspace selection (ledger #3955): a selection link (a[data-ui-select]) swaps every
//    pane that follows its role and pushes the new address; with no script it is a GET.
// 14. Host fetch transport: window.ikigaiUiFetch, if set, receives each shell-owned fetch;
//    it is looked up at request time so a host script may load later.
// 15. A form confirmed by a passkey (ledger #5654): a form[data-ui-passkey] is submitted here,
//    never by htmx. Its fields are read ONCE, at the press, and posted to the challenge path
//    the attribute names (a path on this page's origin, else refused); the host answers WebAuthn
//    request options; navigator.credentials.get asks for the assertion; the same fields and the
//    assertion are posted once to the form's action. The host verifies and decides. A second
//    press while one is pending starts nothing; a field changed meanwhile refuses the save; an
//    assertion is never kept, logged, put in an address or sent twice, and the form is never
//    resent automatically. Neither step follows a redirect. The challenge request also names the
//    action's path as passkey-action, so the host binds the challenge to the address written.
//    Once the assertion is sent, a lost connection, a 5xx or a broken-off answer is said as not
//    known whether it was saved. A success's or a 4xx refusal's HTML may speak: its
//    [data-ui-said] text is said, and a form[data-ui-passkey] with the form's id replaces it.
//    Every ending is one sentence in #status, the form stays filled in,
//    and focus returns to its submit button. The contract is docs/design/passkey-form.md.
(function () {
  "use strict";
  // Look up the host hook for each request: its script may load after this one.
  function shellFetch(url, init) {
    var hook = window.ikigaiUiFetch;
    if (typeof hook !== "function") return window.fetch(url, init);
    try {
      return Promise.resolve(hook(url, init));
    } catch (error) {
      return Promise.reject(error);
    }
  }

(function () {
  "use strict";
  var KEY = "ikigai-ui:theme";
  var THEMES = ["auto", "light", "dark", "high-contrast"];
  var root = document.documentElement;
  // Before first paint: the token stylesheet hides a chooser's Apply button under it.
  root.setAttribute("data-ui-script", "");

  // ---- 1. the theme -------------------------------------------------------------------------
  function known(theme) {
    return THEMES.indexOf(theme) >= 0;
  }
  function remembered() {
    try {
      return window.localStorage.getItem(KEY);
    } catch (e) {
      return null;
    }
  }
  function remember(theme) {
    try {
      if (theme === "auto") window.localStorage.removeItem(KEY);
      else window.localStorage.setItem(KEY, theme);
    } catch (e) {
      // Storage refused (a private window, blocked site data): the URL still carries it.
    }
  }
  var asked = null;
  try {
    asked = new URLSearchParams(window.location.search).get("theme");
  } catch (e) {
    asked = null;
  }
  if (asked && known(asked)) {
    // The door renders it already; applying it again covers a page served without it.
    root.setAttribute("data-theme", asked);
    remember(asked);
  } else {
    var kept = remembered();
    if (kept && known(kept) && root.getAttribute("data-theme") === "auto") {
      root.setAttribute("data-theme", kept);
    }
  }
  // Every chooser shows the theme in force: the server selected the one it rendered, which a
  // remembered choice may have replaced.
  function showTheme(scope) {
    if (!scope || !scope.querySelectorAll) return;
    var theme = root.getAttribute("data-theme");
    if (!known(theme)) return;
    var list = scope.querySelectorAll("select[data-ui-theme]");
    for (var i = 0; i < list.length; i += 1) {
      if (list[i].value !== theme) list[i].value = theme;
    }
  }
  document.addEventListener("DOMContentLoaded", function () {
    showTheme(document);
  });
  // A swap can bring a chooser in.
  document.addEventListener("htmx:load", function (e) {
    showTheme(e.target && e.target.parentNode);
  });
  document.addEventListener("change", function (e) {
    var t = e.target;
    if (!t || !t.matches || !t.matches("select[data-ui-theme]") || !known(t.value)) return;
    root.setAttribute("data-theme", t.value);
    remember(t.value);
    showTheme(document);
  });

  // ---- 2 and 3. refusals, failures and the status region -------------------------------------
  function quiet(elt) {
    if (!elt || !elt.closest) return false;
    // A live view's own request is a refetch, never a message (5).
    return !!(elt.closest("[data-ui-quiet]") || (elt.hasAttribute && elt.hasAttribute("data-ui-push")));
  }
  function status(text, alert, unseen) {
    var area = document.getElementById("status");
    if (!area) return;
    area.textContent = "";
    if (!text) return;
    var p = document.createElement("p");
    p.className = unseen ? "ui-sr-only" : "ui-note";
    if (alert) p.setAttribute("role", "alert");
    p.textContent = text;
    area.appendChild(p);
  }
  // A note is plain text, never a live region (D13): a region created already holding its text
  // is often not announced, and a second region would say one failure twice. The control
  // points at its note with aria-describedby, so the note is read when focus returns to it, and
  // #status says the sentence once, naming the control.
  var noteSeq = 0;
  var described = [];
  function unlink(control, id) {
    var ids = (control.getAttribute("aria-describedby") || "").split(/\s+/).filter(function (t) {
      return t && t !== id;
    });
    if (ids.length) control.setAttribute("aria-describedby", ids.join(" "));
    else control.removeAttribute("aria-describedby");
  }
  // Every link whose note has left the document (replaced, or swapped away) goes with it.
  function sweep() {
    described = described.filter(function (d) {
      if (document.contains(d.note)) return true;
      unlink(d.control, d.note.id);
      return false;
    });
  }
  function squash(text) {
    return (text || "").replace(/\s+/g, " ").trim();
  }
  // The control's accessible name: aria-labelledby, aria-label, its <label>, or, for a control
  // named by its content, its text. A region with none of these is not named.
  function nameOf(elt) {
    var by = (elt.getAttribute("aria-labelledby") || "").split(/\s+/).filter(Boolean);
    var named = by.map(function (id) {
      var el = document.getElementById(id);
      return el ? squash(el.textContent) : "";
    }).join(" ");
    if (squash(named)) return squash(named);
    if (squash(elt.getAttribute("aria-label"))) return squash(elt.getAttribute("aria-label"));
    if (elt.labels && elt.labels.length) return squash(elt.labels[0].textContent);
    if (elt.matches("button, a[href], summary, [role=button], [role=link], [role=tab], [role=menuitem]")) {
      return squash(elt.textContent);
    }
    return "";
  }
  function noteAt(elt, target, text, code) {
    var main = document.getElementById("main");
    if (!elt || !main || elt === main || !main.contains(elt)) return false;
    var name = nameOf(elt).slice(0, 120);
    var p = document.createElement("p");
    p.className = "ui-note";
    noteSeq += 1;
    p.id = "ui-note-" + noteSeq;
    p.textContent = text;
    if (!target || target === elt) {
      elt.textContent = "";
      elt.appendChild(p);
    } else {
      var next = elt.nextElementSibling;
      if (next && next.classList && next.classList.contains("ui-note")) next.replaceWith(p);
      else elt.insertAdjacentElement("afterend", p);
    }
    sweep();
    var ids = (elt.getAttribute("aria-describedby") || "").split(/\s+/).filter(Boolean);
    ids.push(p.id);
    elt.setAttribute("aria-describedby", ids.join(" "));
    described.push({ control: elt, note: p });
    // A 403 marks the control aria-disabled and nothing more (ledger #3547): `disabled` would
    // take a button out of the tab order, and with it the refusal its description holds. It stays
    // focusable and announces as unavailable; `inert` below blocks its activation.
    if (code === 403) elt.setAttribute("aria-disabled", "true");
    // The visible note is beside the control, so the mirror is for assistive technology only.
    status(name ? name + ": " + text : text, false, true);
    return true;
  }
  // A refused form (ledger #3355): an InvalidArgument naming one of the form's fields
  // ("invalid argument `email`: …") lands on that field: its note beside it, aria-invalid, and
  // focus on it, the first field in error. Anything else is the form's note, as for any control.
  function fieldOf(form, text) {
    var m = /invalid argument `([^`]+)`:\s*([\s\S]*)/.exec(text || "");
    if (!m || !form.elements) return null;
    var field = form.elements.namedItem(m[1]);
    if (!field || !field.matches || !field.matches("input, select, textarea")) return null;
    return { field: field, text: m[2] || text };
  }
  function fail(detail, text, code) {
    var elt = detail && detail.elt;
    if (quiet(elt)) return;
    var named = elt && elt.tagName === "FORM" ? fieldOf(elt, text) : null;
    if (named && noteAt(named.field, elt, named.text, code)) {
      named.field.setAttribute("aria-invalid", "true");
      focusOn(named.field);
      return;
    }
    if (elt && elt.tagName === "FORM") {
      if (!noteAt(elt, document.getElementById("status"), text, code)) status(text, true);
      return;
    }
    if (!noteAt(elt, detail && detail.target, text, code)) status(text, true);
  }
  // A refused control (aria-disabled, above) does nothing when activated: a click (which Enter
  // and Space on a button are), a form submit it would make, or any request htmx would send for
  // it. Capture on the document runs before htmx's listener on the control, and before the
  // browser's default (a submit, a link followed). A refused <form> is not inert: its fields stay
  // editable and it may be sent again.
  var CONTROL = "button, a[href], input, select, textarea, summary, [role=button], [role=link], [role=menuitem], [role=tab]";
  function inert(el) {
    var c = el && el.closest ? el.closest(CONTROL) : null;
    return !!c && c.getAttribute("aria-disabled") === "true";
  }
  function block(e) {
    e.preventDefault();
    e.stopImmediatePropagation();
  }
  document.addEventListener("click", function (e) {
    if (inert(e.target)) block(e);
  }, true);
  document.addEventListener("submit", function (e) {
    if (inert(e.submitter)) block(e);
  }, true);
  document.addEventListener("htmx:confirm", function (e) {
    var elt = e.detail && e.detail.elt;
    if (elt && elt.tagName !== "FORM" && inert(elt)) e.preventDefault();
  });
  // ---- 2a. riding out a restart (ledger #3810) ----------------------------------------------
  // A GET that gets a 502, 503 or 504, or no answer at all, is the host restarting or briefly
  // down, so it is sent again rather than shown as a failure: exponential backoff with full
  // jitter (each wait a random part of base x 2^n, capped at 30 s), never sooner than the
  // answer's Retry-After, until the limit has passed since the first failure. Then the last
  // failure is shown as any other. #status says "Reconnecting…" once, politely, while any
  // request is being retried, and is cleared when the last one succeeds. Only a GET is resent:
  // resending a write safely needs an idempotency key the page does not have. Quiet elements
  // retry on their own and are left alone. The limit and base are read from <html>
  // (data-ui-retry-limit, data-ui-retry-base, in milliseconds) at each failure, so a host can
  // make its pages and the faces it frames give up at the same moment.
  var RETRY_LIMIT = 90000;
  var RETRY_BASE = 1000;
  var RETRY_CAP = 30000;
  var RECONNECTING = "Reconnecting\u2026";
  function setting(name, fallback) {
    var raw = root.getAttribute(name);
    if (raw === null || !/^\s*\d+\s*$/.test(raw)) return fallback;
    return parseInt(raw, 10);
  }
  // Retry-After in seconds or as an HTTP date, in milliseconds from now; 0 when absent.
  function retryAfter(xhr) {
    var raw = null;
    try {
      raw = xhr && xhr.getResponseHeader ? xhr.getResponseHeader("Retry-After") : null;
    } catch (err) {
      raw = null;
    }
    if (!raw) return 0;
    raw = raw.trim();
    if (/^\d+$/.test(raw)) return parseInt(raw, 10) * 1000;
    var at = Date.parse(raw);
    return isNaN(at) ? 0 : Math.max(0, at - Date.now());
  }
  function temporary(code) {
    return code === 0 || code === 502 || code === 503 || code === 504;
  }
  function isGet(detail) {
    var rc = detail && detail.requestConfig;
    return !!rc && String(rc.verb || "").toLowerCase() === "get";
  }
  // One session per element being retried: { elt, first, attempt, timer }.
  var sessions = [];
  var bySession = new WeakMap(); // xhr -> the session that sent it
  var resending = null; // the session whose request htmx is issuing right now
  var reconnectNote = null;
  function sessionOf(elt) {
    for (var i = 0; i < sessions.length; i += 1) if (sessions[i].elt === elt) return sessions[i];
    return null;
  }
  function reconnectShown() {
    var area = document.getElementById("status");
    return !!reconnectNote && !!area && area.contains(reconnectNote);
  }
  function endSession(s) {
    if (s.timer) window.clearTimeout(s.timer);
    s.timer = null;
    sessions = sessions.filter(function (x) { return x !== s; });
    if (!sessions.length) {
      // Cleared only if it is still what #status says: anything said since stays.
      if (reconnectShown()) status("", false);
      reconnectNote = null;
    }
  }
  // true when the failure will be retried; false when it is to be shown now.
  function retry(detail, code) {
    var elt = detail && detail.elt;
    if (!elt || quiet(elt) || !temporary(code) || !isGet(detail)) return false;
    var xhr = detail.xhr;
    var s = (xhr && bySession.get(xhr)) || null;
    if (s && sessions.indexOf(s) < 0) s = null; // superseded: this failure starts afresh
    if (!s) {
      var old = sessionOf(elt);
      if (old) endSession(old);
      s = { elt: elt, first: Date.now(), attempt: 0, timer: null };
      sessions.push(s);
    }
    var limit = setting("data-ui-retry-limit", RETRY_LIMIT);
    var base = setting("data-ui-retry-base", RETRY_BASE);
    var remaining = limit - (Date.now() - s.first);
    var floor = retryAfter(xhr);
    if (remaining <= 0 || floor > remaining || !document.contains(elt)) {
      endSession(s);
      return false;
    }
    var ceiling = Math.min(RETRY_CAP, base * Math.pow(2, s.attempt));
    var wait = Math.min(remaining, Math.max(floor, Math.random() * ceiling));
    s.attempt += 1;
    if (!reconnectShown()) {
      status(RECONNECTING, false);
      var area = document.getElementById("status");
      reconnectNote = area ? area.firstElementChild : null;
    }
    var etc = detail.etc || {};
    var rc = detail.requestConfig;
    var target = detail.target && document.contains(detail.target) ? detail.target : undefined;
    s.timer = window.setTimeout(function () {
      s.timer = null;
      if (!document.contains(s.elt)) return endSession(s);
      resending = s;
      try {
        window.htmx.ajax("GET", rc.path, {
          source: s.elt,
          event: rc.triggeringEvent,
          target: target,
          swap: etc.swapOverride,
          select: etc.select,
          headers: etc.headers,
          values: etc.values,
        });
      } catch (err) {
        endSession(s);
      } finally {
        resending = null;
      }
    }, wait);
    return true;
  }
  document.addEventListener("htmx:responseError", function (e) {
    var xhr = e.detail && e.detail.xhr;
    var code = xhr && xhr.status;
    if (retry(e.detail, code)) return;
    var text = ((xhr && xhr.responseText) || "").trim().slice(0, 500);
    fail(e.detail, text || "The server refused that.", code);
  });
  document.addEventListener("htmx:sendError", function (e) {
    if (retry(e.detail, 0)) return;
    fail(e.detail, "The server did not answer.", 0);
  });
  document.addEventListener("htmx:beforeRequest", function (e) {
    var d = e.detail || {};
    if (resending && d.elt === resending.elt) {
      // The same request again: what #status says stays.
      if (d.xhr) bySession.set(d.xhr, resending);
    } else {
      // A new request from an element being retried supersedes the retry.
      var old = d.elt && sessionOf(d.elt);
      if (old) endSession(old);
      if (!quiet(d.elt) && !(sessions.length && reconnectShown())) status("", false);
    }
    if (d.target && d.target.setAttribute) d.target.setAttribute("aria-busy", "true");
  });
  document.addEventListener("htmx:afterRequest", function (e) {
    var d = e.detail || {};
    if (d.target && d.target.removeAttribute) d.target.removeAttribute("aria-busy");
    var s = d.xhr && bySession.get(d.xhr);
    if (s && d.successful && sessions.indexOf(s) >= 0) endSession(s);
  });

  // A form whose Sink answers one sentence marked [data-ui-said][data-ui-keep] (a person's
  // preferences, ledger #5203) is not swapped for the sentence: it is swapped for its
  // re-rendered self, the element of the same id read again from this page's address, so it
  // shows what is stored now (a cleared choice back at "No preference", a profile's effect).
  // Focus follows rule 4 (the control of the same id), and #status says the sentence once,
  // politely, after the swap (the refetch's request would clear it otherwise). If the refetch
  // fails, the form stays as it is and the sentence is still said.
  document.addEventListener("htmx:beforeSwap", function (e) {
    var d = e.detail || {};
    var elt = d.elt;
    if (!elt || !elt.matches || !elt.matches("form[data-ui-form]") || !d.xhr) return;
    if (d.xhr.status < 200 || d.xhr.status >= 300) return;
    var text = d.xhr.responseText || "";
    if (text.indexOf("data-ui-keep") < 0) return;
    var p = new DOMParser().parseFromString(text, "text/html").querySelector("[data-ui-said][data-ui-keep]");
    if (!p) return;
    d.shouldSwap = false;
    var sentence = p.textContent;
    // The control that had focus, by its place among the form's controls (a button has no id).
    var at = Array.prototype.indexOf.call(elt.elements || [], document.activeElement);
    var say = function () {
      var fresh = elt.id && document.getElementById(elt.id);
      if (fresh && fresh !== elt && at >= 0 && fresh.elements && fresh.elements[at]) {
        focusOn(fresh.elements[at]);
      }
      status(sentence, false);
    };
    if (!elt.id || !window.htmx || !window.htmx.ajax) { say(); return; }
    var sel = "#" + (window.CSS && CSS.escape ? CSS.escape(elt.id) : elt.id);
    window.htmx.ajax("GET", window.location.pathname + window.location.search, {
      target: elt, swap: "outerHTML", select: sel
    }).then(say, say);
  });

  // ---- 4. focus after a swap ------------------------------------------------------------------
  // What had focus as each swap began, by its request (swaps can overlap: a poll's swap must not
  // overwrite what a person's swap found). null when nothing had: focus on <body> is a page
  // nobody has focused yet, never focus lost, so a background poll or a lazily loaded region
  // does not take focus and scroll the page to itself (ledger #2899).
  var hadFocus = new WeakMap();
  var lastHad = null;
  function focusable(el) {
    return el.matches("a[href], button, input, select, textarea, [tabindex]");
  }
  function focusOn(el) {
    if (!el) return;
    if (!focusable(el)) el.setAttribute("tabindex", "-1");
    el.focus();
  }
  function lost() {
    var a = document.activeElement;
    return !a || a === document.body || !document.contains(a);
  }
  document.addEventListener("htmx:beforeSwap", function (e) {
    var d = e.detail || {};
    var a = document.activeElement;
    lastHad = a && a !== document.body && document.contains(a) ? a : null;
    if (d.xhr) hadFocus.set(d.xhr, lastHad);
  });
  document.addEventListener("htmx:afterSettle", function (e) {
    var d = e.detail || {};
    var target = d.target;
    if (!target) return;
    // A quiet element's swap never moves focus on purpose, but it may still have taken it.
    if (target.id === "main" && !quiet(d.elt)) {
      focusOn(target.querySelector("h1, h2") || target);
      return;
    }
    var had = d.xhr && hadFocus.has(d.xhr) ? hadFocus.get(d.xhr) : lastHad;
    // Only a swap that took the element that HAD focus re-homes it.
    if (!had || !lost()) return;
    var again = had.id && document.getElementById(had.id);
    var region = document.contains(target) ? target : target.id && document.getElementById(target.id);
    focusOn(again || region || document.getElementById("main"));
  });

  // ---- 5. live views ----------------------------------------------------------------------------
  var stream = null;
  var subscribed = "";
  // The live views a cut reached while their own request was in flight: [{ el, paths }].
  var pending = [];
  // In flight, kept on the element itself (htmx's htmx-request class goes on the INDICATOR).
  var inFlight = new WeakSet();
  var rates = new WeakMap();
  var replacements = new WeakMap();
  var sentBy = new WeakMap();
  var refusalSaid = false;
  // Set at pagehide when a stream was open: if the page comes back from the back-forward cache,
  // its next stream is a reopen.
  var away = false;
  function pushUrl() {
    var meta = document.querySelector('meta[name="ikigai-ui-push"]');
    return meta && meta.getAttribute("content");
  }
  function declared(el) {
    var named = (el.getAttribute("data-ui-push") || "").trim();
    if (!named) named = (el.getAttribute("hx-get") || "").trim();
    return named ? named.split(/\s+/) : [];
  }
  function views() {
    return Array.prototype.slice.call(document.querySelectorAll("[data-ui-push]"));
  }
  function busy(el) {
    return inFlight.has(el);
  }
  // beforeSend, not beforeRequest: a request another handler cancels is never sent and never
  // reaches afterRequest, so marking it at beforeRequest would hold its cuts forever.
  document.addEventListener("htmx:beforeSend", function (e) {
    var d = e.detail || {};
    if (!d.elt || !d.elt.hasAttribute || !d.elt.hasAttribute("data-ui-push")) return;
    inFlight.add(d.elt);
    if (d.xhr) sentBy.set(d.xhr, d.elt);
  });
  // afterRequest names the element only while it is in the document (after an outerHTML swap
  // it names the parent, measured), so the request is matched by its xhr.
  document.addEventListener("htmx:afterRequest", function (e) {
    var d = e.detail || {};
    var elt = (d.xhr && sentBy.get(d.xhr)) || d.elt;
    if (elt) inFlight["delete"](elt);
  });
  // Milliseconds between push refetches; invalid values use the one-second default.
  function interval(el) {
    var value = el.getAttribute("data-ui-push-rate");
    return value !== null && /^\d+$/.test(value) && Number.isSafeInteger(Number(value))
      ? Number(value) : 1000;
  }
  function cut(el) {
    var state = rates.get(el);
    if (!state) { state = { last: -Infinity, timer: null, ready: true }; rates.set(el, state); }
    if (!state.ready) { hold(el, declared(el)); return; }
    var delay = state.last + interval(el) - performance.now();
    if (delay > 0) {
      hold(el, declared(el));
      if (state.timer === null) state.timer = window.setTimeout(function () {
        state.timer = null;
        flush(null);
      }, Math.min(delay, 2147483647));
      return;
    }
    state.last = performance.now();
    el.dispatchEvent(new CustomEvent("ikigai:cut"));
  }
  // An outerHTML swap creates a new element. Carry its clock and any held cut to that
  // element, but wait for afterSettle before dispatching, when htmx has wired it.
  document.addEventListener("htmx:afterSwap", function (e) {
    var old = e.detail && e.detail.xhr && sentBy.get(e.detail.xhr);
    var next = e.target;
    if (!old || document.contains(old) || !next.hasAttribute || !next.hasAttribute("data-ui-push")) return;
    var state = rates.get(old);
    if (state) { state.ready = false; rates.set(next, state); }
    replacements.set(old, next);
  });
  // Every view that declared one of `paths` (every view, for null) is refetched now, or once its
  // request in flight settles. What is held is the VIEW, not its paths: holding paths would
  // send the cut again to every other view on them, whose refetch would hold it again, a loop
  // for as long as the request is out.
  function refresh(paths) {
    views().forEach(function (el) {
      var mine = declared(el);
      var hit = paths === null || mine.some(function (p) { return paths.indexOf(p) >= 0; });
      if (!hit) return;
      if (busy(el)) hold(el, mine);
      else cut(el);
    });
  }
  function hold(el, paths) {
    for (var i = 0; i < pending.length; i += 1) {
      if (pending[i].el === el || (rates.get(el) && rates.get(el) === rates.get(pending[i].el))) return;
    }
    pending.push({ el: el, paths: paths });
  }
  function subscribe() {
    var url = pushUrl();
    var paths = [];
    views().forEach(function (el) {
      declared(el).forEach(function (p) {
        if (paths.indexOf(p) < 0) paths.push(p);
      });
    });
    paths.sort();
    var key = url && paths.length && window.EventSource ? url + "\n" + paths.join("\n") : "";
    var back = away;
    away = false;
    if (key === subscribed) return;
    subscribed = key;
    var reopened = !!stream || back;
    if (stream) stream.close();
    stream = null;
    if (!key) return;
    var query = paths.map(function (p) { return "path=" + encodeURIComponent(p); }).join("&");
    var opened = new EventSource(url + (url.indexOf("?") >= 0 ? "&" : "?") + query);
    stream = opened;
    if (reopened) {
      // The gap between the old stream and this one ends at this one's first `ready`.
      var gap = function () {
        opened.removeEventListener("ready", gap);
        if (stream === opened) refresh(null);
      };
      opened.addEventListener("ready", gap);
    }
    opened.addEventListener("error", function () {
      // CLOSED is EventSource giving up (a refusal: a 4xx, a wrong media type); CONNECTING is
      // an ordinary reconnect, which is quiet.
      if (opened.readyState !== 2 || stream !== opened || refusalSaid) return;
      refusalSaid = true;
      status("Live updates are off: the server refused this page's update stream. Reload to see changes.", false);
    });
    opened.addEventListener("cut", function (e) {
      var event = null;
      try {
        event = JSON.parse(e.data);
      } catch (err) {
        event = null;
      }
      var named = event && Array.isArray(event.paths) ? event.paths : null;
      // An event this script cannot read is treated as a resync: refetching too much is safe.
      refresh(named);
    });
    opened.addEventListener("resync", function () {
      refresh(null);
    });
  }
  document.addEventListener("DOMContentLoaded", subscribe);
  // Send each held cut whose request is done. A view still in the document gets it now. A view
  // its own swap replaced gets it through its replacement (the element with its id), and only
  // once THAT swap has settled (`settled` names its target): before then htmx has not wired the
  // new element, and an event sent to it is lost (measured). A replaced view with nothing of
  // its id left in the document is dropped; its content is gone. So a live view that swaps
  // outerHTML wants an id.
  function flush(settled) {
    var held = pending;
    pending = [];
    held.forEach(function (h) {
      if (busy(h.el)) return pending.push(h);
      if (document.contains(h.el)) return cut(h.el);
      var replacement = replacements.get(h.el);
      if (replacement && document.contains(replacement)) {
        if (!settled || (settled !== replacement && settled !== h.el && settled.id !== h.el.id)) return pending.push(h);
        h.el = replacement;
        return cut(replacement);
      }
      if (!h.el.id) {
        // Without an id the replacement cannot be told apart: after a settle, its paths are
        // refetched, which may refetch a neighbor too. Refetching too much is safe.
        if (!settled) return pending.push(h);
        return refresh(h.paths);
      }
      var next = document.getElementById(h.el.id);
      if (!next) return;
      if (!settled || (settled !== h.el && settled.id !== h.el.id)) return pending.push(h);
      if (next.hasAttribute("data-ui-push")) cut(next);
    });
  }
  // A failed request swaps nothing and never settles, so a held cut is also sent after it.
  document.addEventListener("htmx:afterRequest", function () {
    window.setTimeout(function () {
      flush(null);
    }, 0);
  });
  document.addEventListener("htmx:afterSettle", function (e) {
    var state = rates.get(e.target);
    if (state) state.ready = true;
    sweep();
    flush((e.detail && e.detail.target) || null);
    subscribe();
  });
  window.addEventListener("pagehide", function () {
    if (stream) stream.close();
    away = !!stream;
    stream = null;
    subscribed = "";
  });
  window.addEventListener("pageshow", function (e) {
    if (e.persisted) subscribe();
  });

  // ---- 6. write that lapses (ledger #3822) ------------------------------------------------------
  // With the host's session answer named in <head> (<meta name="ikigai-ui-session"
  // content="/auth/session">, which ikigai_ui::Pages::session writes), the shell reads it once
  // the page has loaded. Its `writeSeconds` is the write left; at 0 every control that needs
  // write, marked with data-ui-write (on the control, or on a form or region around it), is
  // disabled: aria-disabled, so it keeps its name and its place in the tab order, read-only
  // when it is a text field, and described by a visible note beside the marked element that
  // says why and how to reopen it. Activating it, or submitting a marked form, does nothing (as
  // for a 403, 2). A session that never could write (0 at once, with nothing in `restore`) is
  // told so instead. #status says the sentence once, politely. Content swapped in later is
  // marked as it arrives. An answer with no numeric `writeSeconds`, a failed read, or no meta
  // changes nothing. The countdown is held as a deadline, so a page that slept past it lapses
  // as soon as it is shown again.
  var WRITE_LAPSED = "Writing has lapsed for this session. Sign in again to write; you can still read.";
  var WRITE_NEVER = "This session cannot write: its sign-in only reads. Sign in with write access to make changes.";
  var writeOff = null; // the sentence once write is off
  var writeDeadline = 0;
  var writeTimer = null;
  var writeNoteSeq = 0;
  function writeControls(el) {
    if (el.matches(CONTROL)) return [el];
    return Array.prototype.slice.call(el.querySelectorAll(CONTROL));
  }
  // A workspace's structural controls (ledger #3954, section 5A "A viewer who cannot write"),
  // marked data-ui-write here: its Layout form and every form posting to its edit, revert or
  // copy Sink (the Collapse and Expand toggles, "Add pane", "Revert to version {m}", "Save as"),
  // each pane's "Pane" menu, its splitters and its panes' headings (the drag handles). The
  // workspace is the scope of ONE note, under its heading, that each of them points at.
  // Maximize and Restore (GETs), the tabs and the pane list still work, unsaved.
  var WORKSPACE_SINK = /:(edit|revert|copy)$/;
  function markWorkspace(scope) {
    var roots = [];
    if (scope.matches && scope.querySelector(':scope > nav[aria-label="Panes"]')) roots.push(scope);
    Array.prototype.forEach.call(scope.querySelectorAll('nav[aria-label="Panes"]'), function (nav) {
      if (nav.parentElement && roots.indexOf(nav.parentElement) < 0) roots.push(nav.parentElement);
    });
    roots.forEach(function (ws) {
      ws.setAttribute("data-ui-write-scope", "");
      Array.prototype.forEach.call(ws.querySelectorAll("form"), function (f) {
        var action = "";
        try {
          action = decodeURIComponent(f.getAttribute("action") || "");
        } catch (e) {
          return;
        }
        if ((f.getAttribute("method") || "").toLowerCase() === "post" && WORKSPACE_SINK.test(action)) f.setAttribute("data-ui-write", "");
      });
      Array.prototype.forEach.call(ws.querySelectorAll("details[data-ui-pane-menu], [data-ui-splitter], section.ui-pane > h2"), function (el) {
        el.setAttribute("data-ui-write", "");
      });
    });
  }
  // The one note of a scope (a workspace), under its heading.
  function scopeNote(scope) {
    var p = scope.querySelector(":scope > p[data-ui-write-note]");
    if (p) return p;
    p = document.createElement("p");
    p.className = "ui-note";
    p.setAttribute("data-ui-write-note", "");
    writeNoteSeq += 1;
    p.id = "ui-write-note-" + writeNoteSeq;
    p.textContent = writeOff;
    var h = scope.querySelector(":scope > h1");
    if (h) h.after(p);
    else scope.insertBefore(p, scope.firstChild);
    return p;
  }
  function markWrite(scope) {
    if (!writeOff || !scope || !scope.querySelectorAll) return 0;
    markWorkspace(scope);
    var marked = Array.prototype.slice.call(scope.querySelectorAll("[data-ui-write]"));
    if (scope.matches && scope.matches("[data-ui-write]")) marked.unshift(scope);
    var count = 0;
    marked.forEach(function (el) {
      if (el.hasAttribute("data-ui-write-off")) return;
      // A marked element inside another marked one is covered by the outer one's note.
      if (el.parentElement && el.parentElement.closest("[data-ui-write]")) return;
      el.setAttribute("data-ui-write-off", "");
      var within = el.closest("[data-ui-write-scope]");
      var p;
      if (within) {
        p = scopeNote(within);
      } else {
        p = document.createElement("p");
        p.className = "ui-note";
        writeNoteSeq += 1;
        p.id = "ui-write-note-" + writeNoteSeq;
        p.textContent = writeOff;
        el.insertAdjacentElement("afterend", p);
      }
      // A splitter is a control with no CONTROL tag: aria-disabled, kept in the tab order.
      var controls = el.getAttribute("role") === "separator" ? [el] : writeControls(el);
      controls.forEach(function (c) {
        c.setAttribute("aria-disabled", "true");
        if (c.matches("textarea, input:not([type]), input[type=text], input[type=email], input[type=search], input[type=url], input[type=tel], input[type=number], input[type=password], input[type=date], input[type=time], input[type=datetime-local], input[type=month], input[type=week]")) {
          c.readOnly = true;
        }
        var ids = (c.getAttribute("aria-describedby") || "").split(/\s+/).filter(Boolean);
        ids.push(p.id);
        c.setAttribute("aria-describedby", ids.join(" "));
        described.push({ control: c, note: p });
      });
      count += 1;
    });
    return count;
  }
  function lapse(sentence) {
    if (writeOff) return;
    writeOff = sentence;
    if (writeTimer) window.clearTimeout(writeTimer);
    writeTimer = null;
    // Once, politely; the notes beside the controls are on screen, so it is for assistive
    // technology. A page with nothing marked has nothing that changed, and says nothing.
    if (markWrite(document)) status(sentence, false, true);
  }
  function writeCheck() {
    if (writeOff || !writeDeadline) return;
    if (writeTimer) window.clearTimeout(writeTimer);
    writeTimer = null;
    var left = writeDeadline - Date.now();
    if (left <= 0) return lapse(WRITE_LAPSED);
    // setTimeout holds at most 2^31 - 1 ms; a longer wait is taken in steps.
    writeTimer = window.setTimeout(writeCheck, Math.min(left, 2147483647));
  }
  function writeAnswer(a) {
    if (!a || typeof a !== "object") return;
    var seconds = a.writeSeconds;
    if (typeof seconds !== "number" || !isFinite(seconds) || seconds < 0) return;
    if (seconds > 0) {
      writeDeadline = Date.now() + seconds * 1000;
      return writeCheck();
    }
    // 0 from the start: lapsed when a fresh sign-in would restore something, else never could.
    lapse(Array.isArray(a.restore) && a.restore.length ? WRITE_LAPSED : WRITE_NEVER);
  }
  function readSession() {
    var meta = document.querySelector('meta[name="ikigai-ui-session"]');
    var url = meta && meta.getAttribute("content");
    if (!url || !window.fetch) return;
    shellFetch(url, { credentials: "same-origin", headers: { Accept: "application/json" } })
      .then(function (r) {
        return r.ok ? r.json() : null;
      })
      .then(writeAnswer, function () {
        // No answer, or not JSON: the host reports nothing, so nothing changes.
      });
  }
  // A page composed for a viewer who may write neither the workspace nor a copy of it (ledger
  // #3954, section 5A "A viewer who cannot write") says so in its own note, under the heading
  // (p[data-ui-write-note]): write is off from the start, that note the one every structural
  // control points at.
  function composedOff(scope) {
    if (writeOff || !scope || !scope.querySelector) return;
    var p = scope.querySelector("p[data-ui-write-note]");
    if (p && p.textContent) lapse(p.textContent);
  }
  document.addEventListener("DOMContentLoaded", function () {
    composedOff(document);
    readSession();
  });
  document.addEventListener("htmx:load", function (e) {
    composedOff(e.target);
    markWrite(e.target);
  });
  // A timer does not run while a machine sleeps: the deadline is checked when the page is seen.
  document.addEventListener("visibilitychange", function () {
    if (document.visibilityState === "visible") writeCheck();
  });
  window.addEventListener("pageshow", writeCheck);
  // A marked form, or a request from inside a marked region, is not sent once write is off.
  document.addEventListener("submit", function (e) {
    if (writeOff && e.target && e.target.closest && e.target.closest("[data-ui-write]")) block(e);
  }, true);
  document.addEventListener("htmx:confirm", function (e) {
    var elt = e.detail && e.detail.elt;
    if (writeOff && elt && elt.closest && elt.closest("[data-ui-write]")) e.preventDefault();
  });
})();

// 7. Workspace tabs (ledger #3950). A [data-ui-tabs] group is a real tab list with no script:
// each tab a link to its pane, the pane shown by :target. With the script it follows the ARIA
// tabs pattern: one tab in the tab order (roving tabindex), Left/Right (and Home/End) move
// between tabs and show the one focused, the others' panels `hidden`, and a link into a hidden
// pane (the "Panes" list) shows its tab first. It changes no state on the server.
(function () {
  "use strict";
  function tabsOf(group) {
    return Array.prototype.slice.call(group.querySelectorAll('[role="tablist"] > [role="tab"]'));
  }
  function show(group, tab, focus) {
    tabsOf(group).forEach(function (t) {
      var on = t === tab;
      t.setAttribute("aria-selected", on ? "true" : "false");
      t.setAttribute("tabindex", on ? "0" : "-1");
      var panel = document.getElementById(t.getAttribute("aria-controls"));
      if (panel) panel.hidden = !on;
    });
    if (focus) tab.focus();
  }
  function ready(root) {
    var groups = root.querySelectorAll ? root.querySelectorAll("[data-ui-tabs]") : [];
    Array.prototype.forEach.call(groups, function (group) {
      if (group.hasAttribute("data-ui-tabs-ready")) return;
      var tabs = tabsOf(group);
      if (!tabs.length) return;
      var active = tabs.filter(function (t) { return t.getAttribute("aria-selected") === "true"; })[0] || tabs[0];
      group.setAttribute("data-ui-tabs-ready", "");
      show(group, active, false);
      group.addEventListener("click", function (e) {
        var tab = e.target.closest && e.target.closest('[role="tab"]');
        if (!tab || !group.contains(tab)) return;
        e.preventDefault();
        show(group, tab, true);
      });
      group.addEventListener("keydown", function (e) {
        var tab = e.target.closest && e.target.closest('[role="tab"]');
        if (!tab || e.altKey || e.ctrlKey || e.metaKey) return;
        var all = tabsOf(group);
        var i = all.indexOf(tab);
        var next = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: all.length - 1 }[e.key];
        if (next === undefined) return;
        e.preventDefault();
        show(group, all[(next + all.length) % all.length], true);
      });
    });
  }
  function reveal() {
    var id = decodeURIComponent(location.hash.slice(1));
    var target = id && document.getElementById(id);
    var panel = target && target.closest && target.closest('[role="tabpanel"]');
    var group = panel && panel.closest("[data-ui-tabs-ready]");
    if (!group) return;
    var tab = document.getElementById(panel.getAttribute("aria-labelledby"));
    if (tab) show(group, tab, false);
  }
  document.addEventListener("DOMContentLoaded", function () {
    ready(document);
    reveal();
  });
  document.addEventListener("htmx:load", function (e) {
    ready(e.target);
  });
  window.addEventListener("hashchange", reveal);
})();

// 12. Workspace autosave (ledger #3954, docs/design/workspace.md section 5A "Persistence"). Every
// change to a workspace's layout is one edit, and every edit on the page (a splitter's resize,
// a move, a reorder, a collapse, a close, an add, a revert, a "Save as") goes through ONE queue:
// sent in order, one at a time, each reading its if-version when its turn comes, so it carries
// the version the edit before it wrote. Sections 8 and 9 hand their edits to it.
// - Leaving the page (pagehide): the edits still waiting, at most LEAVE of them, are sent with
//   keepalive, still one after another behind the edit in flight, each with the version the one
//   before it wrote. Any past LEAVE are dropped.
// - A save that succeeds is not announced here (the section that sent it says its sentence).
//   "Revert to version {m}" then names the version in force when the page was opened.
// - An edit refused as a conflict (409: made against a version that is no longer the latest)
//   shows the latest layout and says once in #status "This workspace changed in another
//   window. Showing the latest; your last change was not saved."; the edits queued behind it
//   were made against the screen it replaces, and are dropped.
// - Someone else's workspace (the screen marks it with a [data-ui-shared] note: the viewer may
//   not write it): the first change makes the viewer's OWN copy FIRST (the page's "Save as"
//   form, posted to the copy Sink, which only reads the owner's atom), applies the edit to the
//   copy (version 1), replaces the address with the copy's, shows the copy, and says the copy
//   Sink's one sentence ("This is Alice's workspace. Your change is saved in your own copy, …")
//   once, in #status and in a note under the workspace's heading. Nothing is ever sent to the
//   owner's edit Sink.
// - Any other failure is said once in #status with its reason, the workspace's heading is
//   followed by "Not saved" until a save succeeds, and the section that sent it puts the
//   screen back to the last saved layout, so the screen never shows a layout that is not
//   stored.
(function () {
  "use strict";
  if (!window.fetch || !window.Promise || !window.URLSearchParams || !window.DOMParser) return;
  var CHANGED = "This workspace changed in another window. Showing the latest; your last change was not saved.";
  var PREFIX = "urn:iki:ui:workspace:person:";
  var NO_COPY = "this workspace is not yours, and this page offers no copy of it to save the change in";
  var LEAVE = 8; // the most edits sent on the way out
  var tail = Promise.resolve();
  var waiting = []; // edits not yet sent, in order
  var epoch = 0;
  var leaving = false;
  var copied = false;
  var opened = 0; // the version in force when the page was opened
  function say(text, seen) {
    var area = document.getElementById("status");
    if (!area) return;
    area.textContent = "";
    if (!text) return;
    var p = document.createElement("p");
    p.className = seen ? "ui-note" : "ui-sr-only";
    p.textContent = text;
    area.appendChild(p);
  }
  function root() {
    var nav = document.querySelector('main nav[aria-label="Panes"]');
    return nav ? nav.parentElement : null;
  }
  // The newest if-version any form of the workspace carries.
  function version(r) {
    r = r || root();
    var n = 0;
    if (!r) return n;
    Array.prototype.forEach.call(r.querySelectorAll('input[name="if-version"]'), function (f) {
      var v = parseInt(f.value, 10);
      if (v > n) n = v;
    });
    return n;
  }
  function revertForm(r) {
    var f = r && r.querySelector('form input[name="to-version"]');
    return f ? f.form : null;
  }
  // "Revert to version {m}": once the page has saved a change, m is the version in force when
  // it was opened (the server's form, made for a page with no script, goes back one version).
  function retarget(r) {
    r = r || root();
    var form = revertForm(r);
    if (!form || !(opened >= 1) || version(r) <= opened) return;
    var m = String(opened);
    form.querySelector('input[name="to-version"]').value = m;
    var button = form.querySelector("button");
    if (button) button.textContent = "Revert to version " + m;
    var h = form.querySelector("h3");
    if (h) h.textContent = "Version " + m;
    var hint = form.querySelector("p.ui-hint");
    if (hint) hint.textContent = "Every change is saved as it is made. Reverting writes version " + m + "'s layout as a new version.";
  }
  function bump(to) {
    var r = root();
    if (!r) return;
    Array.prototype.forEach.call(r.querySelectorAll('input[name="if-version"]'), function (f) {
      f.value = String(to);
    });
    retarget(r);
  }
  function note(attr, text) {
    var r = root();
    var h = r && r.querySelector(":scope > h1");
    if (!h) return;
    var old = r.querySelector(":scope > p[" + attr + "]");
    if (!text) {
      if (old) old.remove();
      return;
    }
    if (old) return;
    var p = document.createElement("p");
    p.className = "ui-note";
    p.setAttribute(attr, "");
    p.textContent = text;
    h.after(p);
  }
  function workspaceIri() {
    var at = location.pathname.indexOf("/workspace/");
    return at < 0 ? "" : decodeURIComponent(location.pathname.slice(at + 11));
  }
  // `url` (a Sink's address for workspace `from`) for workspace `to`.
  function moved(url, from, to) {
    var forms = [
      [from, to],
      [from.replace(/:/g, "%3A"), to.replace(/:/g, "%3A")],
      [encodeURIComponent(from), encodeURIComponent(to)],
    ];
    for (var i = 0; i < forms.length; i++) {
      if (url.indexOf(forms[i][0]) >= 0) return url.split(forms[i][0]).join(forms[i][1]);
    }
    return null;
  }
  function isCopy(form) {
    return !!form && decodeURIComponent(form.getAttribute("action") || "").slice(-5) === ":copy";
  }
  function copyForm() {
    var r = root();
    var label = r && r.querySelector('form input[name="label"]');
    return label && isCopy(label.form) ? label.form : null;
  }
  // The screen says the workspace is not the viewer's to write (section 5A "A shared workspace").
  function shared() {
    var r = root();
    return !copied && !!(r && r.querySelector("[data-ui-shared]"));
  }
  function post(url, body, keepalive) {
    return shellFetch(url, {
      method: "POST",
      body: body,
      credentials: "same-origin",
      keepalive: !!keepalive,
      headers: { "HX-Request": "true" },
    }).then(function (r) {
      return r.text().then(function (t) {
        return { ok: r.ok, status: r.status, text: t };
      });
    });
  }
  function said(text) {
    var doc = new DOMParser().parseFromString(text, "text/html");
    var p = doc.querySelector("[data-ui-said]");
    return { doc: doc, said: p ? p.textContent : "" };
  }
  function failure(answer) {
    var e = new Error(answer.text ? said(answer.text).said || answer.text.replace(/<[^>]*>/g, "").trim() : "the server answered " + answer.status);
    e.status = answer.status;
    return e;
  }
  // A copy Sink's answer: the copy's IRI (its [data-ui-workspace] link) and its sentence.
  function copyOf(answer) {
    if (!answer.ok) throw failure(answer);
    var parsed = said(answer.text);
    var link = parsed.doc.querySelector("[data-ui-workspace]");
    var iri = link && link.getAttribute("data-ui-workspace");
    if (!iri || iri.indexOf(PREFIX) !== 0) throw new Error("the copy could not be opened");
    return { iri: iri, said: parsed.said, page: pageOf(iri) };
  }
  // The workspace page's address for `iri`, in this page's own path.
  function pageOf(iri) {
    var here = location.pathname.slice(0, location.pathname.indexOf("/workspace/") + 11);
    return here + encodeURIComponent(iri).replace(/%3A/gi, ":");
  }
  // The first change to someone else's workspace: the viewer's own copy FIRST, the edit applied
  // to it at version 1, the address replaced. Resolves with the edit's answer, as on the copy.
  function adopt(url, body, keepalive) {
    var form = copyForm();
    var from = workspaceIri();
    var label = form.querySelector('input[name="label"]');
    var copyBody = new URLSearchParams();
    copyBody.set("label", label ? label.value : "");
    return post(form.action, copyBody, keepalive).then(function (answer) {
      var copy = copyOf(answer);
      var editUrl = from && moved(url, from, copy.iri);
      if (!editUrl) throw new Error("the copy could not be opened");
      copied = true;
      opened = 1;
      history.replaceState(history.state, "", pageOf(copy.iri) + location.search + location.hash);
      body.set("if-version", "1");
      return post(editUrl, body, keepalive).then(function (edited) {
        edited.copied = copy.said;
        edited.version = 1;
        return edited;
      });
    });
  }
  // One edit: `body()` read when its turn comes (with if-version set), POSTed to `url()`.
  // `then(answer)` runs on success, `fail(error)` on any refusal; a conflict also shows the
  // latest (`latest()`, the section's own rebuild) after `fail`. `rebuilds`: its `then` shows
  // the saved layout anew (else a copy is shown here). `copy`: a "Save as", sent as it is.
  function enqueue(job) {
    var item = { epoch: epoch, job: job, started: false };
    if (leaving && waiting.length >= LEAVE) return tail;
    waiting.push(item);
    tail = tail.then(function () {
      return run(item);
    });
    return tail;
  }
  function run(item) {
    if (item.started) return Promise.resolve();
    item.started = true;
    waiting = waiting.filter(function (w) { return w !== item; });
    var job = item.job;
    if (item.epoch !== epoch) return Promise.resolve();
    var body = job.body();
    if (!body) return Promise.resolve();
    var url = job.url();
    if (job.copy) return post(url, body, leaving).then(job.then).catch(function (e) {
      say((job.what || "The workspace was not copied") + ": " + (e && e.message ? e.message : "no answer") + ".", true);
    });
    var n = version();
    body.set("if-version", String(n));
    // Someone else's workspace, and no way to a copy of it: refused here, never posted to the
    // owner's edit Sink (section 5A "A shared workspace").
    if (shared() && !copyForm()) {
      var refused = new Error(NO_COPY);
      if (job.fail) job.fail(refused);
      note("data-ui-not-saved", "Not saved");
      say((job.what || "The layout was not saved") + ": " + NO_COPY + ".", true);
      return Promise.resolve();
    }
    var sent = shared() ? adopt(url, body, leaving) : post(url, body, leaving);
    return sent.then(function (answer) {
      if (!answer.ok) throw failure(answer);
      bump((answer.version || n) + 1);
      note("data-ui-not-saved", "");
      return Promise.resolve(job.then ? job.then(answer) : null).then(function () {
        if (!answer.copied) return null;
        // The copy, shown: its page (the address is the copy's now), unless the section that
        // sent the edit just did.
        var shown = !job.rebuilds && window.ikigaiUiEdits.rebuild ? window.ikigaiUiEdits.rebuild() : null;
        return Promise.resolve(shown).then(function () {
          note("data-ui-copied", answer.copied);
          say(answer.copied, false);
        });
      });
    }).catch(function (e) {
      if (job.fail) job.fail(e);
      if (e && e.status === 409) {
        epoch += 1;
        return Promise.resolve(job.latest ? job.latest() : null).then(function () {
          say(CHANGED, true);
        }, function () {
          say(CHANGED, true);
        });
      }
      note("data-ui-not-saved", "Not saved");
      say((job.what || "The layout was not saved") + ": " + (e && e.message ? e.message : "no answer") + ".", true);
    });
  }
  // Leaving: what is still waiting is sent with keepalive, in the same chain (behind the edit
  // in flight, each with the version the one before it wrote), at most LEAVE of it.
  window.addEventListener("pagehide", function () {
    leaving = true;
    waiting.slice(LEAVE).forEach(function (item) {
      item.started = true;
    });
    waiting = waiting.slice(0, LEAVE);
  });
  window.addEventListener("pageshow", function (e) {
    if (e.persisted) leaving = false;
  });
  document.addEventListener("DOMContentLoaded", function () {
    opened = version();
  });
  Object.defineProperty(window, "ikigaiUiEdits", {
    value: {
      enqueue: enqueue,
      say: say,
      root: root,
      version: version,
      retarget: retarget,
      copyOf: copyOf,
      CHANGED: CHANGED,
    },
  });
})();

// 8. Workspace splitters (ledger #3951, docs/design/workspace.md section 5A "Resize by
// dragging"). The html face puts a role="separator" [data-ui-splitter] between each two children
// of a split, not focusable, with the "Layout" form (a `resize` edit: op, if-version and one
// share{path}.{i} per child) as the way that works with no script. Here, for each splitter whose
// workspace has that form:
// - it joins the tab order. Left/Up and Right/Down move it by 10 thousandths (1%), with Shift by
//   100; Home and End move it to either minimum. Its aria-valuenow (the first child's share),
//   aria-valuemin/max and aria-valuetext ("Dashboard 30%, Session 70%") follow as it moves, so a
//   keyboard resize says nothing in #status. It saves one second after the last key, or when it
//   loses focus.
// - a mouse, a pen or a finger drags it (Pointer Events with pointer capture, not HTML drag and
//   drop, which touch does not have). The two children resize live, once per animation frame,
//   and nothing is composed or refetched. Neither child goes below 16rem wide (8rem tall in a
//   stacked split) nor below a share of 50, and a share moves in steps of 10, so a drag and the
//   keys land on the same shares. The drag saves once, on pointerup, and #status says once
//   "Dashboard is now 30% wide." Escape during a drag, pointercancel, or a capture lost without
//   a pointerup puts it back and saves nothing (SC 2.5.2).
// - a save is the Layout form's own fields, with the new shares, POSTed to its action through
//   the page's one edit queue (section 12): the same edit the form makes, one at a time, in
//   order with every other edit. A save that succeeds says nothing and the form's if-version
//   moves on to the version it wrote; one that fails puts the shares back to the last saved
//   (section 12 says why once in #status, and shows the latest layout after a conflict). A
//   keyboard save still waiting for its second when the page is left is sent then, with
//   keepalive. An aria-disabled splitter does nothing.
(function () {
  "use strict";
  var MIN = 50;
  var STEP = 10;
  var BIG = 100;
  var WAIT = 1000;
  var pending = []; // keyboard saves waiting for their second: { split, timer }
  function children(split) {
    return Array.prototype.filter.call(split.children, function (c) {
      return c.classList.contains("ui-share");
    });
  }
  function splitters(split) {
    return Array.prototype.filter.call(split.children, function (c) {
      return c.hasAttribute("data-ui-splitter");
    });
  }
  // The split's path in the layout ("", ".1", ".1.0"), from the splits around it, as the Layout
  // form names its fields: share{path}.{i}.
  function pathOf(split) {
    var path = "";
    var el = split;
    for (;;) {
      var share = el.parentElement;
      var outer = share && share.parentElement;
      if (!share || !share.classList.contains("ui-share") || !outer || !outer.classList.contains("ui-split")) break;
      path = "." + children(outer).indexOf(share) + path;
      el = outer;
    }
    return path;
  }
  function rootOf(split) {
    var el = split;
    while (el.parentElement && el.parentElement.classList.contains("ui-share") &&
      el.parentElement.parentElement && el.parentElement.parentElement.classList.contains("ui-split")) {
      el = el.parentElement.parentElement;
    }
    return el;
  }
  // The workspace's Layout form: the nearest one around the split with a `resize` op.
  function formOf(split) {
    for (var el = rootOf(split).parentElement; el; el = el.parentElement) {
      var op = el.querySelector('form input[name="op"][value="resize"]');
      if (op && op.form) return op.form;
    }
    return null;
  }
  function field(form, split, i) {
    return form.querySelector('input[name="share' + pathOf(split) + "." + i + '"]');
  }
  function saved(split) {
    var form = formOf(split);
    if (!form) return null;
    var out = [];
    var n = children(split).length;
    for (var i = 0; i < n; i++) {
      var f = field(form, split, i);
      var v = f && parseInt(f.value, 10);
      if (!f || !(v >= MIN)) return null;
      out.push(v);
    }
    return out;
  }
  function percent(v) {
    return (v % 10 === 0 ? v / 10 : (v / 10).toFixed(1)) + "%";
  }
  function names(sep) {
    var label = sep.getAttribute("aria-label") || "";
    var m = /^Resize (.*) and (.*)$/.exec(label);
    return m ? [m[1], m[2]] : ["", ""];
  }
  function row(split) {
    return window.getComputedStyle(split).flexDirection.indexOf("row") === 0;
  }
  // The least share each side of splitter i may keep: 50, or what 16rem (8rem stacked) is of
  // the two children's room, whichever is more.
  function least(split, i, values) {
    var kids = children(split);
    var horizontal = row(split);
    var size = function (el) {
      var r = el.getBoundingClientRect();
      return horizontal ? r.width : r.height;
    };
    var room = size(kids[i]) + size(kids[i + 1]);
    var rem = parseFloat(window.getComputedStyle(document.documentElement).fontSize) || 16;
    var px = (horizontal ? 16 : 8) * rem;
    var total = values[i] + values[i + 1];
    var lo = MIN;
    if (room > 2 * px) lo = Math.max(MIN, Math.ceil((total * px) / room / STEP) * STEP);
    if (lo > total - lo) lo = MIN;
    return { lo: lo, hi: total - lo, room: room, total: total };
  }
  function show(split, values) {
    children(split).forEach(function (kid, i) {
      kid.style.flexGrow = String(values[i]);
    });
    splitters(split).forEach(function (sep) {
      var i = parseInt(sep.getAttribute("data-ui-splitter"), 10);
      var b = least(split, i, values);
      var n = names(sep);
      sep.setAttribute("aria-valuenow", String(values[i]));
      sep.setAttribute("aria-valuemin", String(b.lo));
      sep.setAttribute("aria-valuemax", String(b.hi));
      sep.setAttribute("aria-valuetext", n[0] + " " + percent(values[i]) + ", " + n[1] + " " + percent(values[i + 1]));
    });
  }
  function current(split) {
    return split.uiShares ? split.uiShares.slice() : saved(split);
  }
  // Splitter i at `value`, kept within its bounds; the shares of the two beside it change.
  function moved(split, i, values, value) {
    var b = least(split, i, values);
    var v = Math.min(b.hi, Math.max(b.lo, value));
    var out = values.slice();
    out[i] = v;
    out[i + 1] = b.total - v;
    return out;
  }
  function say(text, seen) {
    var area = document.getElementById("status");
    if (!area) return;
    area.textContent = "";
    if (!text) return;
    var p = document.createElement("p");
    p.className = seen ? "ui-note" : "ui-sr-only";
    p.textContent = text;
    area.appendChild(p);
  }
  // One resize, through the page's one edit queue (section 12): the Layout form's own fields
  // with the new shares, its if-version read when its turn comes.
  // The split at `path` in the page's workspace now: `split` while it is on the page, else
  // the one a rebuild put in its place (a copy made by an earlier edit rebuilds the workspace,
  // its Layout form then posting to the copy's edit Sink).
  function live(split, path, edits) {
    if (split.isConnected) return split;
    var r = edits.root();
    if (!r) return null;
    var all = r.querySelectorAll(".ui-split");
    for (var i = 0; i < all.length; i++) {
      if (pathOf(all[i]) === path) return all[i];
    }
    return null;
  }
  function save(split, values, keepalive) {
    var edits = window.ikigaiUiEdits;
    if (!formOf(split) || !edits) return;
    var path = pathOf(split);
    var before = null;
    // The split and its Layout form read when the edit's turn comes, as `send` reads its form:
    // never the form captured when it was queued, which may be the owner's.
    var at = null;
    var form = null;
    edits.enqueue({
      url: function () {
        return form.action;
      },
      body: function () {
        at = live(split, path, edits);
        form = at && formOf(at);
        if (!form) return null;
        before = (at.uiSaved || saved(at) || values).slice();
        values.forEach(function (v, i) {
          var f = field(form, at, i);
          if (f) f.value = String(v);
        });
        return new URLSearchParams(new FormData(form));
      },
      then: function () {
        var now = live(split, path, edits) || at;
        now.uiSaved = values.slice();
        // A split a rebuild put in place shows the layout before this edit: shown as saved.
        if (now !== split) {
          now.uiShares = values.slice();
          show(now, values);
        }
      },
      fail: function () {
        // The screen never shows a layout that is not stored.
        var now = live(split, path, edits) || at;
        if (!before || !now) return;
        var f0 = formOf(now);
        before.forEach(function (v, i) {
          var f = f0 && field(f0, now, i);
          if (f) f.value = String(v);
        });
        now.uiShares = before.slice();
        show(now, before);
      },
      latest: function () {
        return edits.rebuild ? edits.rebuild() : null;
      },
    });
    void keepalive;
  }
  function later(split) {
    flush(split, false, true);
    pending.push({
      split: split,
      timer: window.setTimeout(function () {
        flush(split, false);
      }, WAIT),
    });
  }
  // A keyboard save waiting for its second, now (or dropped, with `drop`).
  function flush(split, keepalive, drop) {
    pending = pending.filter(function (p) {
      if (split && p.split !== split) return true;
      window.clearTimeout(p.timer);
      if (!drop) save(p.split, p.split.uiShares, keepalive);
      return false;
    });
  }
  function off(sep) {
    return sep.getAttribute("aria-disabled") === "true" || !!(sep.closest && sep.closest("[data-ui-write-off]"));
  }
  function wire(sep) {
    var split = sep.parentElement;
    var i = parseInt(sep.getAttribute("data-ui-splitter"), 10);
    var drag = null;
    sep.setAttribute("tabindex", "0");
    sep.setAttribute("data-ui-splitter-ready", "");
    function end(keep) {
      if (!drag) return;
      var d = drag;
      drag = null;
      if (d.frame) window.cancelAnimationFrame(d.frame);
      sep.removeAttribute("data-ui-dragging");
      if (sep.hasPointerCapture && sep.hasPointerCapture(d.pointer)) sep.releasePointerCapture(d.pointer);
      if (!keep || d.values[i] === d.start[i]) {
        split.uiShares = d.start;
        show(split, d.start);
        return;
      }
      split.uiShares = d.values;
      show(split, d.values);
      save(split, d.values, false);
      var n = names(sep);
      say(n[0] + " is now " + percent(d.values[i]) + (row(split) ? " wide." : " tall."));
    }
    sep.addEventListener("pointerdown", function (e) {
      if (drag || off(sep) || !e.isPrimary || (e.pointerType === "mouse" && e.button !== 0)) return;
      var values = current(split);
      if (!values) return;
      e.preventDefault();
      flush(split, false);
      sep.focus({ preventScroll: true });
      sep.setPointerCapture(e.pointerId);
      sep.setAttribute("data-ui-dragging", "");
      var b = least(split, i, values);
      drag = {
        pointer: e.pointerId,
        from: row(split) ? e.clientX : e.clientY,
        start: values,
        values: values,
        room: b.room,
        frame: 0,
      };
    });
    sep.addEventListener("pointermove", function (e) {
      if (!drag || e.pointerId !== drag.pointer) return;
      var delta = (row(split) ? e.clientX : e.clientY) - drag.from;
      var raw = drag.start[i] + (drag.room > 0 ? ((drag.start[i] + drag.start[i + 1]) * delta) / drag.room : 0);
      drag.values = moved(split, i, drag.start, Math.round(raw / STEP) * STEP);
      if (!drag.frame) {
        drag.frame = window.requestAnimationFrame(function () {
          if (!drag) return;
          drag.frame = 0;
          show(split, drag.values);
        });
      }
    });
    sep.addEventListener("pointerup", function (e) {
      if (drag && e.pointerId === drag.pointer) end(true);
    });
    sep.addEventListener("pointercancel", function (e) {
      if (drag && e.pointerId === drag.pointer) end(false);
    });
    sep.addEventListener("lostpointercapture", function (e) {
      if (drag && e.pointerId === drag.pointer) end(false);
    });
    sep.addEventListener("keydown", function (e) {
      if (e.key === "Escape" && drag) {
        e.preventDefault();
        return end(false);
      }
      if (drag || off(sep) || e.altKey || e.ctrlKey || e.metaKey) return;
      var values = current(split);
      if (!values) return;
      var step = e.shiftKey ? BIG : STEP;
      var b = least(split, i, values);
      var to = {
        ArrowLeft: values[i] - step,
        ArrowUp: values[i] - step,
        ArrowRight: values[i] + step,
        ArrowDown: values[i] + step,
        Home: b.lo,
        End: b.hi,
      }[e.key];
      if (to === undefined) return;
      e.preventDefault();
      var next = moved(split, i, values, to);
      if (next[i] === values[i]) return;
      split.uiShares = next;
      show(split, next);
      later(split);
    });
    sep.addEventListener("blur", function () {
      flush(split, false);
    });
  }
  function ready(root) {
    var all = root.querySelectorAll ? root.querySelectorAll("[data-ui-splitter]:not([data-ui-splitter-ready])") : [];
    Array.prototype.forEach.call(all, function (sep) {
      var split = sep.parentElement;
      if (!split || !split.classList.contains("ui-split") || !window.fetch) return;
      var values = saved(split);
      if (!values) return;
      wire(sep);
      split.uiSaved = values.slice();
      show(split, values);
    });
  }
  document.addEventListener("DOMContentLoaded", function () {
    ready(document);
  });
  document.addEventListener("htmx:load", function (e) {
    ready(e.target);
  });
  window.addEventListener("pagehide", function () {
    flush(null, true);
  });
})();

// 9. Workspace rearrange (ledger #3952, docs/design/workspace.md section 5A "Rearrange"). The
// html face gives each pane a "Pane" menu (a <details> of edit forms: "Move…", "Put in tabs
// with…", and on a tab "Move tab earlier" and "Move tab later"), each posting one `move` or
// `reorder` edit to the workspace's edit Sink with if-version; with no script the Sink answers a
// page that says what changed and links back. Here:
// - a pane's heading is its drag handle (Pointer Events with capture, so a finger works too).
//   Past a few pixels, the pane under the pointer shows one of five drop targets: left, right,
//   above, below (the outer quarter of the part of it on screen) or into tabs (its middle), outlined and labelled in words ("Right of
//   Dashboard"), and only those its data-ui-drop offers (the server leaves out what would break
//   a bound) and never tabs with a pane of its own tab group. Letting go there sends the `move`
//   edit the "Move…" form would; letting go anywhere else, Escape, or pointercancel sends nothing.
// - a tab dragged along its tab list shows where it would go; letting go sends one `reorder`.
//   A press that does not move is a click, as before.
// - the menu's forms are sent the same way, not by htmx: one edit at a time.
// - an edit that is saved is shown without composing pane content anew on the screen: the page's
//   workspace is fetched again, and each pane's EXISTING element (its content, its live
//   subscription) is moved into the new layout in the DOM, so the reading order and the "Panes"
//   list match the screen. Only its menu and its drop places are taken from the new markup.
//   Focus goes to the moved pane's heading, and #status says the Sink's one sentence (read as
//   text from its answer's [data-ui-said]). An edit that is refused changes nothing on the
//   screen and says why once in #status.
(function () {
  "use strict";
  if (!window.fetch || !window.DOMParser || !window.URLSearchParams) return;
  var THRESHOLD = 6;
  var EDGE = 0.25;
  var drag = null;
  var swallowClick = false;
  function workspaceOf(el) {
    for (var at = el; at; at = at.parentElement) {
      if (at.querySelector && at.querySelector(':scope > nav[aria-label="Panes"]')) return at;
    }
    return null;
  }
  function editForm(root) {
    return root && root.querySelector("details[data-ui-pane-menu] form");
  }
  function paneOf(el) {
    return el && el.closest && el.closest("section.ui-pane[id^='pane-']");
  }
  function keyOf(pane) {
    return pane.id.slice(5);
  }
  function labelOf(pane) {
    return pane.getAttribute("aria-label") || keyOf(pane);
  }
  function say(text, seen) {
    var area = document.getElementById("status");
    if (!area) return;
    area.textContent = "";
    if (!text) return;
    var p = document.createElement("p");
    p.className = seen ? "ui-note" : "ui-sr-only";
    p.textContent = text;
    area.appendChild(p);
  }
  // The newest if-version any form of this workspace carries (the splitter moves the Layout
  // form's on as it saves).
  function version(root) {
    var n = 0;
    Array.prototype.forEach.call(root.querySelectorAll('input[name="if-version"]'), function (f) {
      var v = parseInt(f.value, 10);
      if (v > n) n = v;
    });
    return n;
  }
  function heading(key) {
    var h = document.querySelector("#pane-" + key + " > h2");
    if (!h) return null;
    h.setAttribute("tabindex", "-1");
    return h;
  }
  // The page's workspace fetched again, each pane's existing element moved into it.
  function rebuild(root) {
    var url = location.href.split("#")[0];
    return shellFetch(url, { credentials: "same-origin" }).then(function (r) {
      if (!r.ok) throw new Error("the workspace could not be read again (" + r.status + ")");
      return r.text();
    }).then(function (html) {
      var doc = new DOMParser().parseFromString(html, "text/html");
      var nav = doc.querySelector('main nav[aria-label="Panes"]');
      if (!nav) throw new Error("the workspace could not be read again");
      var fresh = document.importNode(nav.parentElement, true);
      Array.prototype.forEach.call(root.querySelectorAll("section.ui-pane[id^='pane-']"), function (old) {
        var next = fresh.querySelector("#" + old.id);
        if (!next) return;
        // Collapsed or expanded (ledger #3953): the new element, which has (or has not) its
        // content; every other pane keeps its own.
        if ((old.getAttribute("data-ui-collapsed") || "false") !== (next.getAttribute("data-ui-collapsed") || "false")) return;
        var menu = old.querySelector(":scope > details[data-ui-pane-menu]");
        var nextMenu = next.querySelector(":scope > details[data-ui-pane-menu]");
        if (menu && nextMenu) menu.replaceWith(nextMenu);
        else if (nextMenu) old.insertBefore(nextMenu, old.children[2] || null);
        // The header toggles too (whether a Collapse is offered depends on the siblings).
        var h2 = old.querySelector(":scope > h2");
        Array.prototype.forEach.call(old.querySelectorAll(":scope > form.ui-pane-toggle"), function (f) { f.remove(); });
        Array.prototype.slice.call(next.querySelectorAll(":scope > form.ui-pane-toggle")).reverse().forEach(function (f) {
          if (h2) h2.after(f);
        });
        old.setAttribute("data-ui-drop", next.getAttribute("data-ui-drop") || "");
        old.removeAttribute("data-ui-dragged");
        next.replaceWith(old);
      });
      // "Revert to version {m}" names the version in force when the page was opened (ledger
      // #3954), once a change has been saved.
      if (window.ikigaiUiEdits) window.ikigaiUiEdits.retarget(fresh);
      root.replaceWith(fresh);
      if (window.htmx && window.htmx.process) window.htmx.process(fresh);
      fresh.dispatchEvent(new CustomEvent("htmx:load", { bubbles: true }));
      return fresh;
    });
  }
  // One edit, through the page's one edit queue (section 12), then the layout rebuilt, focus on
  // `key`'s heading and the one sentence said. A refusal changes nothing on the screen.
  function send(root, fields, key, url) {
    var form = editForm(root);
    var edits = window.ikigaiUiEdits;
    if ((!form && !url) || !edits) return;
    var action = url || form.action;
    edits.enqueue({
      what: "The layout was not changed",
      rebuilds: true,
      url: function () {
        // The workspace's own edit form now: a copy made by an earlier edit moved it.
        var now = editForm(edits.root() || root);
        return url || (now ? now.action : action);
      },
      body: function () {
        var body = new URLSearchParams();
        Object.keys(fields).forEach(function (k) {
          body.set(k, fields[k]);
        });
        return body;
      },
      then: function (answer) {
        var parsed = new DOMParser().parseFromString(answer.text, "text/html");
        var p = parsed.querySelector("[data-ui-said]");
        var said = p ? p.textContent : "";
        // The pane focus goes to, as the Sink marks it (after a close, the one that took its
        // place; after an add, the new one): its own attribute, never any pane link.
        var back = parsed.querySelector("[data-ui-focus-pane]");
        if (back) key = back.getAttribute("data-ui-focus-pane") || key;
        var keep = fields["to-version"] !== undefined && document.activeElement;
        return rebuild(edits.root() || root).then(function (fresh) {
          if (keep && keep.form) {
            // Revert: focus stays on its button, kept in the same place.
            var again = fresh.querySelector('form input[name="to-version"]');
            var button = again && again.form.querySelector("button");
            if (button) button.focus();
            say(said, false);
            return;
          }
          land(fresh, fields, key, said);
        });
      },
      latest: function () {
        return rebuild(edits.root() || root);
      },
    });
  }
  function land(fresh, fields, key, said) {
    // After a Collapse or Expand, focus stays on the toggle (now Expand or Collapse, in the
    // same place); after any other edit, on the pane's heading.
    var toggle = (fields.op === "collapse" || fields.op === "expand") &&
      document.querySelector("#pane-" + key + " > form.ui-pane-toggle > button[aria-expanded]");
    if (toggle) {
      toggle.focus();
      say(said, false);
      return;
    }
    var h = heading(key) || (fresh && fresh.querySelector("section.ui-pane > h2"));
    // A pane in a tab that is not shown (the one that took a closed pane's place may be)
    // has its tab shown first, so focus lands on it and never on <body>.
    var panel = h && h.closest('[role="tabpanel"]');
    if (panel && (panel.hidden || panel.classList.contains("ui-tabpanel-inactive"))) {
      var tab = document.getElementById(panel.getAttribute("aria-labelledby") || "");
      if (tab) tab.click();
    }
    if (h) {
      h.setAttribute("tabindex", "-1");
      h.focus({ preventScroll: false });
    }
    say(said, false);
  }
  if (window.ikigaiUiEdits) {
    window.ikigaiUiEdits.rebuild = function () {
      var r = window.ikigaiUiEdits.root();
      return r ? rebuild(r) : null;
    };
  }
  function fieldsOf(form) {
    var out = {};
    new FormData(form).forEach(function (v, k) {
      out[k] = String(v);
    });
    return out;
  }
  // The menu's forms: sent here, not by htmx (capture, before htmx hears the submit).
  document.addEventListener("submit", function (e) {
    var form = e.target;
    var menu = form && form.closest && form.closest("details[data-ui-pane-menu]");
    // The workspace's "Add pane" form, a pane's "Open in a new pane" and its header Collapse or
    // Expand (ledger #3953) are sent the same way; Maximize and Restore are GETs, left to load.
    var other = !menu && form && form.querySelector && (form.method || "").toLowerCase() === "post" &&
      form.querySelector('input[name="op"][value="add"], input[name="op"][value="collapse"], input[name="op"][value="expand"]');
    // The toolbar's "Revert to version {m}" (ledger #3954): the same queue, to the revert Sink.
    var reverting = !menu && !other && form && form.querySelector && form.querySelector('input[name="to-version"]');
    // "Save as a new workspace": a copy, then the copy opened.
    var saving = !menu && !other && !reverting && form && form.querySelector &&
      form.querySelector('input[name="label"]') &&
      decodeURIComponent(form.getAttribute("action") || "").slice(-5) === ":copy";
    var root = (menu || other || reverting || saving) && workspaceOf(menu || form);
    if (!root) return;
    e.preventDefault();
    e.stopPropagation();
    var fields = fieldsOf(form);
    if (menu) menu.open = false;
    if (saving) return saveAs(form, fields);
    send(root, fields, fields.pane || fields.to || (menu && menu.getAttribute("data-ui-pane-menu")), reverting ? form.action : null);
  }, true);
  // "Save as a new workspace" (ledger #3954): through the one edit queue, so it copies the
  // layout with every edit made before it saved; then the copy is opened.
  function saveAs(form, fields) {
    var edits = window.ikigaiUiEdits;
    if (!edits) return;
    edits.enqueue({
      copy: true,
      what: "The workspace was not copied",
      url: function () {
        return form.action;
      },
      body: function () {
        var body = new URLSearchParams();
        body.set("label", fields.label || "");
        return body;
      },
      then: function (answer) {
        location.assign(edits.copyOf(answer).page);
      },
    });
  }
  // A page that arrives with a sentence to say (a maximized workspace, ledger #3953) moves focus
  // to its Restore toggle (aria-pressed="true"). The server renders the sentence at load as
  // #ui-said and Restore carries aria-describedby="ui-said", so a screen reader says Restore's
  // name, role and the sentence as its description, once, when focus lands: no live-region
  // change, so no race with the reader settling on the new document, and #status stays empty
  // (the sentence is not heard twice). Only that announced load moves focus; an ordinary load
  // leaves it where it is. It waits for `load`, then a frame: the address ends in #pane-{key},
  // and scrolling to that fragment runs the browser's focusing steps, which put focus back on
  // the viewport (the pane's section is not focusable) if Restore were focused before it.
  window.addEventListener("load", function () {
    if (!document.querySelector("main [data-ui-announce]")) return;
    window.requestAnimationFrame(function () {
      var restore = document.querySelector('main section.ui-pane > form.ui-pane-toggle > button[aria-pressed="true"][aria-describedby]');
      if (restore) restore.focus();
    });
  });
  // Escape in an open menu closes it and puts focus back on its summary.
  document.addEventListener("keydown", function (e) {
    if (e.key !== "Escape") return;
    if (drag) {
      e.preventDefault();
      return cancel();
    }
    var menu = e.target.closest && e.target.closest("details[data-ui-pane-menu][open]");
    if (!menu) return;
    e.preventDefault();
    menu.open = false;
    menu.querySelector("summary").focus();
  });
  // Write is off (section 6): the handle itself, or (for a tab, which still switches) the
  // workspace's edit forms.
  function off(el) {
    if (el.closest && el.closest("[data-ui-write-off]")) return true;
    var form = editForm(workspaceOf(el));
    return !!(form && form.closest("[data-ui-write-off]"));
  }
  function marker(cls) {
    var m = document.createElement("div");
    m.className = cls;
    m.setAttribute("aria-hidden", "true");
    m.hidden = true;
    document.body.appendChild(m);
    return m;
  }
  // The drop target under (x, y), or null.
  function target(x, y) {
    var under = document.elementFromPoint(x, y);
    var pane = paneOf(under);
    if (!pane || pane === drag.pane || workspaceOf(pane) !== drag.root) return null;
    // The part of the pane on screen: a pane taller than the viewport has its edges there.
    var b = pane.getBoundingClientRect();
    var r = { left: Math.max(b.left, 0), top: Math.max(b.top, 0) };
    r.width = Math.min(b.right, window.innerWidth) - r.left;
    r.height = Math.min(b.bottom, window.innerHeight) - r.top;
    if (r.width <= 0 || r.height <= 0) return null;
    var fx = (x - r.left) / r.width;
    var fy = (y - r.top) / r.height;
    var near = [["left", fx], ["right", 1 - fx], ["above", fy], ["below", 1 - fy]].sort(function (a, b) {
      return a[1] - b[1];
    })[0];
    var place = near[1] < EDGE ? near[0] : "tabs";
    var offered = (pane.getAttribute("data-ui-drop") || "").split(/\s+/);
    if (offered.indexOf(place) < 0) return null;
    var group = drag.pane.closest("[data-ui-tabs]");
    if (place === "tabs" && group && group.contains(pane)) return null;
    var box = { left: r.left, top: r.top, width: r.width, height: r.height };
    if (place === "left" || place === "right") box.width = r.width / 2;
    if (place === "right") box.left = r.left + r.width / 2;
    if (place === "above" || place === "below") box.height = r.height / 2;
    if (place === "below") box.top = r.top + r.height / 2;
    var name = labelOf(pane);
    var words = { left: "Left of ", right: "Right of ", above: "Above ", below: "Below ", tabs: "Into tabs with " }[place] + name;
    return { key: keyOf(pane), place: place, box: box, words: words };
  }
  function show(t) {
    var m = drag.marker;
    if (!t) {
      m.hidden = true;
      return;
    }
    m.hidden = false;
    m.style.left = t.box.left + "px";
    m.style.top = t.box.top + "px";
    m.style.width = t.box.width + "px";
    m.style.height = t.box.height + "px";
    if (!m.firstChild) m.appendChild(document.createElement("span"));
    m.firstChild.textContent = t.words;
  }
  function tabs(list) {
    return Array.prototype.slice.call(list.querySelectorAll(':scope > [role="tab"]'));
  }
  function tabIndex(x) {
    var others = tabs(drag.list).filter(function (t) {
      return t !== drag.handle;
    });
    var i = 0;
    others.forEach(function (t) {
      var r = t.getBoundingClientRect();
      if (x > r.left + r.width / 2) i++;
    });
    var at = others[i] || others[others.length - 1];
    var r = at.getBoundingClientRect();
    return { index: i, x: others[i] ? r.left - 2 : r.right + 2, top: r.top, height: r.height };
  }
  function cleanup() {
    if (!drag) return;
    var d = drag;
    drag = null;
    if (d.marker) d.marker.remove();
    if (d.pane) d.pane.removeAttribute("data-ui-dragged");
    if (d.handle.hasPointerCapture && d.handle.hasPointerCapture(d.pointer)) d.handle.releasePointerCapture(d.pointer);
  }
  function cancel() {
    if (drag && drag.started) swallowClick = drag.kind === "tab";
    cleanup();
  }
  document.addEventListener("pointerdown", function (e) {
    if (drag || !e.isPrimary || (e.pointerType === "mouse" && e.button !== 0)) return;
    var handle = e.target.closest && e.target.closest("[data-ui-handle]");
    var root = handle && workspaceOf(handle);
    if (!root || !editForm(root) || off(handle)) return;
    var kind = handle.getAttribute("role") === "tab" ? "tab" : "pane";
    var pane = kind === "tab" ? document.getElementById("pane-" + handle.id.slice(4)) : paneOf(handle);
    if (!pane) return;
    // No text selection, and no native drag of a tab's link, which would cancel the pointer.
    e.preventDefault();
    drag = {
      kind: kind,
      root: root,
      handle: handle,
      pane: pane,
      list: handle.parentElement,
      pointer: e.pointerId,
      x: e.clientX,
      y: e.clientY,
      started: false,
      at: null,
    };
    handle.setPointerCapture(e.pointerId);
  });
  document.addEventListener("pointermove", function (e) {
    if (!drag || e.pointerId !== drag.pointer) return;
    if (!drag.started) {
      if (Math.abs(e.clientX - drag.x) + Math.abs(e.clientY - drag.y) < THRESHOLD) return;
      drag.started = true;
      drag.marker = marker(drag.kind === "tab" ? "ui-tab-drop" : "ui-drop");
      if (drag.kind === "pane") drag.pane.setAttribute("data-ui-dragged", "");
    }
    e.preventDefault();
    if (drag.kind === "tab") {
      var t = tabIndex(e.clientX);
      drag.at = t;
      var m = drag.marker;
      m.hidden = false;
      m.style.left = t.x + "px";
      m.style.top = t.top + "px";
      m.style.height = t.height + "px";
      return;
    }
    drag.at = target(e.clientX, e.clientY);
    show(drag.at);
  });
  document.addEventListener("pointerup", function (e) {
    if (!drag || e.pointerId !== drag.pointer) return;
    var d = drag;
    if (!d.started) {
      cleanup();
      return;
    }
    if (d.kind === "tab") swallowClick = true;
    cleanup();
    var key = keyOf(d.pane);
    if (d.kind === "tab") {
      var now = tabs(d.list).indexOf(d.handle);
      if (d.at && d.at.index !== now) send(d.root, { op: "reorder", pane: key, index: String(d.at.index) }, key);
      return;
    }
    if (d.at) send(d.root, { op: "move", pane: key, to: d.at.key, place: d.at.place }, key);
  });
  document.addEventListener("pointercancel", function (e) {
    if (drag && e.pointerId === drag.pointer) cancel();
  });
  document.addEventListener("dragstart", function (e) {
    if (e.target.closest && e.target.closest("[data-ui-handle]")) e.preventDefault();
  });
  // A tab dragged is not also followed as a link.
  document.addEventListener("click", function (e) {
    if (!swallowClick) return;
    swallowClick = false;
    e.preventDefault();
    e.stopPropagation();
  }, true);
  function ready(root) {
    var all = root.querySelectorAll ? root.querySelectorAll("section.ui-pane[id^='pane-'] > h2, [data-ui-tabs] [role='tab']") : [];
    Array.prototype.forEach.call(all, function (h) {
      var ws = workspaceOf(h);
      if (!ws || !editForm(ws)) return;
      h.setAttribute("data-ui-handle", "");
      h.setAttribute("draggable", "false");
    });
  }
  document.addEventListener("DOMContentLoaded", function () {
    ready(document);
  });
  document.addEventListener("htmx:load", function (e) {
    ready(e.target);
  });
})();

// 10. Keyboard movement between panes (ledger #3956, docs/design/workspace.md section 5 "The
// accessible equivalent of a tiled layout", decision 11). The "Panes" list always works; with the
// script, Alt+Shift+Arrow Right moves focus to the next pane's heading and Alt+Shift+Arrow Left
// to the previous one's, wrapping at either end. F6 is the desktop convention, but browsers take
// it for the address bar, so the web face uses a modifier combination no browser takes; with a
// modifier, SC 2.1.4 (character key shortcuts) does not apply. (GPUI will use F6 and Ctrl+F6.)
// - the panes are the workspace's section.ui-pane elements in document order, which is the
//   reading order and the "Panes" list's order (section 9 keeps the DOM in layout order). Only a
//   pane that is shown is a stop: in a tab group, the shown tab's pane (its tab list moves
//   between the others); a maximized workspace has only its one pane in the page. A collapsed
//   pane is a stop: it keeps its heading.
// - from inside a pane, the next or previous one; from anywhere else on the page (the "Panes"
//   list, the toolbar, <body>), the first pane after focus or the last one before it.
// - focus moves to the pane's <h2> (tabindex="-1"), so a screen reader says the pane's region
//   and its heading. Nothing is said in #status and nothing changes on the server.
// - an editable field (a text input, a textarea, contenteditable) keeps the keys: there
//   Alt+Shift+Arrow selects by word on macOS. The "Panes" list is the way out of one.
// - each workspace's "Panes" list says the keys, in a paragraph the script adds (so it is shown
//   only where the keys work): "Next pane: Alt+Shift+Arrow Right. Previous pane: Alt+Shift+Arrow
//   Left."
(function () {
  "use strict";
  var KEYS = "Next pane: Alt+Shift+Arrow Right. Previous pane: Alt+Shift+Arrow Left.";
  function shown(pane) {
    for (var at = pane; at && at !== document.body; at = at.parentElement) {
      if (at.hidden) return false;
    }
    return true;
  }
  function panesOf(root) {
    return Array.prototype.filter.call(root.querySelectorAll("section.ui-pane[id^='pane-']"), function (p) {
      return shown(p) && p.querySelector(":scope > h2");
    });
  }
  function workspaces() {
    return Array.prototype.map.call(document.querySelectorAll('main nav[aria-label="Panes"]'), function (n) {
      return n.parentElement;
    });
  }
  function editable(el) {
    if (!el || !el.tagName) return false;
    if (el.isContentEditable || el.tagName === "TEXTAREA") return true;
    if (el.tagName !== "INPUT") return false;
    var type = (el.getAttribute("type") || "text").toLowerCase();
    return ["text", "search", "url", "tel", "email", "password", "number"].indexOf(type) !== -1;
  }
  function move(forward) {
    var at = document.activeElement;
    var roots = workspaces();
    var root = roots.filter(function (r) { return at && r.contains(at); })[0] || roots[0];
    if (!root) return false;
    var all = panesOf(root);
    if (!all.length) return false;
    var here = at && at.closest && at.closest("section.ui-pane[id^='pane-']");
    var i = here ? all.indexOf(here) : -1;
    var next;
    if (i !== -1) {
      next = all[(i + (forward ? 1 : -1) + all.length) % all.length];
    } else if (!at || at === document.body || !root.contains(at)) {
      next = forward ? all[0] : all[all.length - 1];
    } else {
      // Focus in the workspace but in no pane: the first pane after it, or the last before it.
      var after = all.filter(function (p) {
        return at.compareDocumentPosition(p) & Node.DOCUMENT_POSITION_FOLLOWING;
      });
      var before = all.filter(function (p) {
        return at.compareDocumentPosition(p) & Node.DOCUMENT_POSITION_PRECEDING;
      });
      next = forward ? (after[0] || all[0]) : (before[before.length - 1] || all[all.length - 1]);
    }
    var h = next.querySelector(":scope > h2");
    h.setAttribute("tabindex", "-1");
    h.focus();
    return true;
  }
  document.addEventListener("keydown", function (e) {
    if (!e.altKey || !e.shiftKey || e.ctrlKey || e.metaKey) return;
    if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
    if (e.defaultPrevented || editable(e.target)) return;
    if (move(e.key === "ArrowRight")) e.preventDefault();
  });
  function ready() {
    workspaces().forEach(function (root) {
      var nav = root.querySelector(':scope > nav[aria-label="Panes"]');
      if (!nav || nav.querySelector(":scope > [data-ui-pane-keys]")) return;
      var p = document.createElement("p");
      p.className = "ui-pane-keys";
      p.setAttribute("data-ui-pane-keys", "");
      p.textContent = KEYS;
      nav.appendChild(p);
    });
  }
  document.addEventListener("DOMContentLoaded", ready);
  // A rebuilt workspace (section 9) or a swapped-in one is a new list.
  document.addEventListener("htmx:load", ready);
})();

// ---- 11. linked selection (ledger #3942) --------------------------------------------------------
(function () {
  "use strict";
  // "2 selected. Contacts holds 2 of them; Topics holds 1 of them; Board holds none of them."
  // On a workspace each pane is given only the roles it follows, so when the views were given
  // sets of different sizes each says its own: "Fields holds 2 of its 2 selected; Trail holds
  // none of its 1 selected."
  function sentence(root) {
    var views = root.querySelectorAll("main [data-ui-holds]");
    if (!views.length) return "";
    var counted = [];
    Array.prototype.forEach.call(views, function (p) {
      var nums = (p.getAttribute("data-ui-holds") || "").split(" ");
      var n = parseInt(nums[0], 10);
      var m = parseInt(nums[1], 10);
      if (!(n >= 0) || !(m > 0)) return;
      var pane = p.closest("section.ui-pane[aria-label]");
      var name = (pane && pane.getAttribute("aria-label")) || p.getAttribute("data-ui-view") || "A view";
      counted.push({ name: name, n: n === 0 ? "none" : String(n), m: m });
    });
    if (!counted.length) return "";
    var of = counted[0].m;
    var same = counted.every(function (c) { return c.m === of; });
    var parts = counted.map(function (c) {
      return c.name + " holds " + c.n + (same ? " of them" : " of its " + c.m + " selected");
    });
    return (same ? of + " selected. " : "") + parts.join("; ") + ".";
  }
  // Whether the address names a selection: a `select.{role}` or `selected` parameter.
  function addressed() {
    var names = [];
    try {
      new URLSearchParams(window.location.search).forEach(function (v, k) {
        if (v) names.push(k);
      });
    } catch (e) {
      return false;
    }
    return names.some(function (k) {
      return k === "selected" || k.indexOf("select.") === 0;
    });
  }
  document.addEventListener("DOMContentLoaded", function () {
    if (!addressed() || document.querySelector("main [data-ui-announce]")) return;
    var text = sentence(document);
    var area = document.getElementById("status");
    if (!text || !area) return;
    // After a frame, so the live region is in the tree before it changes (ledger #3565).
    window.setTimeout(function () {
      area.textContent = "";
      var p = document.createElement("p");
      p.className = "ui-sr-only";
      p.textContent = text;
      area.appendChild(p);
    }, 100);
  });
})();

// 13. Workspace selection (ledger #3955, docs/design/workspace.md section 3 "Where selection
// lives: in the address"). A pane that emits a role renders its results' links as selection
// links: a[data-ui-select="{role}"] to the same workspace with select.{role}= changed (and an
// "Open" link beside it to the resource's home). With no script, a click is a GET of the whole
// workspace with the new selection, every pane composed on the server. Here it is boosted:
// - the new address is the page's own with only select.{role}= changed (so a selection another
//   pane made since this pane was composed is kept), and it is pushed onto the history;
// - the page at that address is fetched once, and every pane whose data-ui-follows names the
//   role is swapped by its own new section: the pane the link is in too, when it follows the
//   role (decided 2026-11-29), so the page shows what a GET with no script shows. A pane that
//   does not follow the role keeps its very element;
// - every other select.{role}= the page still carries (the Panes list, a pane's Maximize form,
//   the other selection links) is brought up to the new address, so nothing on the page puts
//   the old selection back; the Panes list is taken from the new page, as it says what each
//   pane shows;
// - focus stays on the link that was activated; when its pane was swapped, it moves to the
//   same link in the new section (the same role and IRI). #status says one sentence, politely:
//   "{x} selected. {A} and {B} now show it." {x} is the link's label without the "(selected)"
//   words section 11's marks add. Never one per pane, and a swapped live pane's refetch says
//   nothing (D9);
// - Back and Forward move through selections: the panes that follow a role whose value differs
//   between the two addresses are swapped the same way, focus kept on the selection link that
//   had it, and nothing is said;
// - anything that fails (no answer, a refusal, a page without the panes) loads the address as
//   a whole page instead, as with no script.
(function () {
  "use strict";
  if (!window.fetch || !window.DOMParser || !window.URLSearchParams || !window.history || !history.pushState) return;
  var busy = false;
  // The selection the panes on screen show, as the address says it.
  var shown = selected(new URL(location.href));
  function workspaceOf(el) {
    for (var at = el; at; at = at.parentElement) {
      if (at.querySelector && at.querySelector(':scope > nav[aria-label="Panes"]')) return at;
    }
    return null;
  }
  function say(text) {
    var area = document.getElementById("status");
    if (!area) return;
    area.textContent = "";
    if (!text) return;
    var p = document.createElement("p");
    p.className = "ui-sr-only";
    p.textContent = text;
    area.appendChild(p);
  }
  function follows(pane, role) {
    return (" " + (pane.getAttribute("data-ui-follows") || "") + " ").indexOf(" " + role + " ") >= 0;
  }
  function panes(root) {
    return Array.prototype.slice.call(root.querySelectorAll("section.ui-pane[id^='pane-']"));
  }
  function words(list) {
    if (list.length < 2) return list.join("");
    return list.slice(0, -1).join(", ") + " and " + list[list.length - 1];
  }
  // A role is a key: [a-z0-9-] words only, as the workspace screen names them.
  var ROLE = /^[a-z0-9-]+$/;
  // The select.* pairs of an address, by role; a select.* key whose role is not a key is not
  // one the workspace reads, so it is left out.
  function selected(url) {
    var out = {};
    url.searchParams.forEach(function (v, k) {
      if (k.indexOf("select.") === 0 && ROLE.test(k.slice(7))) out[k.slice(7)] = v;
    });
    return out;
  }
  function escape(text) {
    return window.CSS && CSS.escape ? CSS.escape(text) : text.replace(/["\\]/g, "\\$&");
  }
  // A selection link's label, as the person reads it, without the words that mark it selected.
  var MARKED = " (selected)";
  function label(link) {
    var text = link.textContent.trim();
    return text.slice(-MARKED.length) === MARKED ? text.slice(0, -MARKED.length) : text;
  }
  // The selection link in `root` that sets `role` to `iri`.
  function linkFor(root, role, iri) {
    var links = root.querySelectorAll('a[data-ui-select="' + escape(role) + '"]');
    for (var i = 0; i < links.length; i++) {
      if (new URL(links[i].href, location.href).searchParams.get("select." + role) === iri) return links[i];
    }
    return null;
  }
  // Every same-workspace address the page carries, brought up to `values` (role to IRI), except
  // a selection link's own role, which is what that link sets.
  function refresh(root, values) {
    var path = location.pathname;
    Array.prototype.forEach.call(root.querySelectorAll("a[href]"), function (a) {
      // A link within the page (a tab, a skip link) stays as it is.
      if ((a.getAttribute("href") || "").charAt(0) === "#") return;
      var url = new URL(a.href, location.href);
      if (url.origin !== location.origin || url.pathname !== path) return;
      var own = a.getAttribute("data-ui-select");
      var changed = false;
      Object.keys(values).forEach(function (role) {
        if (role === own || !url.searchParams.has("select." + role) && !values[role]) return;
        if (url.searchParams.get("select." + role) === values[role]) return;
        url.searchParams.set("select." + role, values[role]);
        changed = true;
      });
      if (changed) a.setAttribute("href", url.pathname + url.search + url.hash);
    });
    // A GET form of the same workspace (a pane's Maximize or Restore) keeps the address as
    // hidden fields: each one set, and one added for a role it did not carry yet.
    Array.prototype.forEach.call(root.querySelectorAll('form[method="get"]'), function (form) {
      var action = new URL(form.getAttribute("action") || location.href, location.href);
      if (action.origin !== location.origin || action.pathname !== path) return;
      Object.keys(values).forEach(function (role) {
        var field = form.querySelector('input[type="hidden"][name="' + escape("select." + role) + '"]');
        if (!field) {
          field = document.createElement("input");
          field.type = "hidden";
          field.name = "select." + role;
          form.insertBefore(field, form.firstChild);
        }
        field.value = values[role];
      });
    });
  }
  // Where focus is to stay: a selection link's pane, role and the IRI it sets.
  function spot(link) {
    var pane = link && link.closest && link.closest("section.ui-pane[id^='pane-']");
    var role = link && link.getAttribute("data-ui-select");
    if (!pane || !ROLE.test(role || "")) return null;
    return { pane: pane.id, role: role, iri: new URL(link.href, location.href).searchParams.get("select." + role) };
  }
  // Focus back on the link `at` names, when its pane was swapped (the element is gone): the same
  // link in the pane's new section, or, when it has none, the pane's heading, never <body>.
  function refocus(at) {
    var fresh = at && document.getElementById(at.pane);
    if (!fresh) return;
    var again = linkFor(fresh, at.role, at.iri) || fresh.querySelector("h2");
    if (!again) return;
    if (again.tagName === "H2" && !again.hasAttribute("tabindex")) again.setAttribute("tabindex", "-1");
    again.focus();
  }
  // The page at `url` fetched once; every pane following any of `roles` swapped. `at` is where
  // focus stays (a selection link's spot); with none, the selection link that has focus.
  function swap(root, url, roles, at) {
    at = at || spot(document.activeElement && document.activeElement.closest && document.activeElement.closest("a[data-ui-select]"));
    return shellFetch(url.href, { credentials: "same-origin", headers: { Accept: "text/html" } }).then(function (r) {
      if (!r.ok) throw new Error("the workspace answered " + r.status);
      return r.text();
    }).then(function (html) {
      var doc = new DOMParser().parseFromString(html, "text/html");
      var nav = doc.querySelector('main nav[aria-label="Panes"]');
      if (!nav) throw new Error("the answer is not the workspace");
      var moved = [];
      var lost = false;
      panes(root).forEach(function (old) {
        if (!roles.some(function (role) { return follows(old, role); })) return;
        var next = doc.getElementById(old.id);
        if (!next) throw new Error("the answer has no " + old.id);
        var fresh = document.importNode(next, true);
        if (at && old.id === at.pane) lost = true;
        old.replaceWith(fresh);
        if (window.htmx && window.htmx.process) window.htmx.process(fresh);
        fresh.dispatchEvent(new CustomEvent("htmx:load", { bubbles: true }));
        moved.push(fresh.getAttribute("aria-label") || fresh.id.slice(5));
      });
      var list = root.querySelector(':scope > nav[aria-label="Panes"]');
      if (list) list.replaceWith(document.importNode(nav, true));
      refresh(root, selected(url));
      if (lost) refocus(at);
      return moved;
    });
  }
  document.addEventListener("click", function (e) {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    var link = e.target.closest && e.target.closest("a[data-ui-select]");
    if (!link) return;
    var role = link.getAttribute("data-ui-select");
    var root = workspaceOf(link);
    var target = new URL(link.href, location.href);
    if (!root || !ROLE.test(role || "") || target.origin !== location.origin || target.pathname !== location.pathname) return;
    e.preventDefault();
    if (busy) return;
    busy = true;
    var url = new URL(location.href);
    url.searchParams.set("select." + role, target.searchParams.get("select." + role) || "");
    url.hash = "";
    var iri = url.searchParams.get("select." + role);
    var name = label(link);
    var pane = link.closest("section.ui-pane[id^='pane-']");
    // Focus stays on the activated link, even where a click does not focus it (Safari): when
    // its own pane follows the role and is swapped, the same link in the new section has it.
    var at = { pane: pane && pane.id, role: role, iri: iri };
    swap(root, url, [role], at).then(function (moved) {
      history.pushState({ ikigaiSelect: true }, "", url.pathname + url.search);
      shown = selected(url);
      if (link.isConnected) link.focus();
      say(moved.length
        ? name + " selected. " + words(moved) + " now " + (moved.length === 1 ? "shows" : "show") + " it."
        : name + " selected.");
    }).catch(function () {
      location.assign(target.href);
    }).then(function () {
      busy = false;
    });
  });
  window.addEventListener("popstate", function () {
    var now = selected(new URL(location.href));
    var root = document.querySelector("main") && workspaceOf(document.querySelector('main nav[aria-label="Panes"]'));
    if (!root) return;
    var roles = Object.keys(now).concat(Object.keys(shown)).filter(function (role, i, all) {
      return all.indexOf(role) === i && now[role] !== shown[role];
    });
    shown = now;
    if (!roles.length) return;
    swap(root, new URL(location.href), roles).catch(function () {
      location.reload();
    });
  });
})();

// ---- 15. a form confirmed by a passkey (ledger #5654) --------------------------------------
(function () {
  var pending = typeof WeakSet === "function" ? new WeakSet() : null;
  var RESERVED = "passkey-";
  function b64url(buf) {
    var bytes = new Uint8Array(buf), s = "";
    for (var i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
    return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  }
  function unb64url(text) {
    var s = String(text).replace(/-/g, "+").replace(/_/g, "/");
    while (s.length % 4) s += "=";
    var raw = atob(s), out = new Uint8Array(raw.length);
    for (var i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
    return out.buffer;
  }
  // A path on this page's own origin: one "/", not "//", no backslash, same origin once resolved.
  function sameOrigin(path) {
    if (typeof path !== "string" || path.charAt(0) !== "/" || path.charAt(1) === "/" || /[\\\s]/.test(path)) return null;
    try {
      var url = new URL(path, location.href);
      return url.origin === location.origin ? url.href : null;
    } catch (err) {
      return null;
    }
  }
  function say(form, text, alert) {
    var area = document.getElementById("status");
    if (!area) return;
    var heading = form.querySelector("h3");
    var name = heading ? heading.textContent.trim() : "";
    area.textContent = "";
    var p = document.createElement("p");
    p.className = "ui-note";
    if (alert) p.setAttribute("role", "alert");
    p.textContent = name ? name + ": " + text : text;
    area.appendChild(p);
  }
  function submitButton(form, submitter) {
    if (submitter && submitter.isConnected && form.contains(submitter)) return submitter;
    return form.querySelector('button:not([type]), button[type="submit"], input[type="submit"]');
  }
  // The fields as the form would submit them, as one urlencoded string; null if one is a file.
  function fields(form, submitter) {
    var data;
    try {
      data = new FormData(form, submitter || undefined);
    } catch (err) {
      data = new FormData(form);
    }
    var out = new URLSearchParams();
    var file = false;
    data.forEach(function (value, key) {
      if (typeof value !== "string") file = true;
      else out.append(key, value);
    });
    return file ? null : out;
  }
  // Neither step follows a redirect (manual): the browser answers an opaque one instead.
  function moved(response) {
    return response.type === "opaqueredirect" || (response.status >= 300 && response.status < 400);
  }
  function refusalOf(code) {
    if (code === 403) return "Nothing was saved: the site refused it. Your passkey did not confirm this change, or you may not make it.";
    if (code === 409) return "Nothing was saved: this was changed somewhere else since you opened it. Reload the page to see the latest, then save again.";
    if (code === 412) return "Nothing was saved: what you edited is no longer the latest version. Reload the page to see the latest, then save again.";
    return "Nothing was saved: the site refused it (status " + code + ").";
  }
  function failureOf(err, started, timeout) {
    var name = err && err.name;
    if (name === "NotAllowedError" && Date.now() - started >= timeout - 1000) {
      return "Nothing was saved: the passkey request timed out. Save again to retry.";
    }
    if (name === "NotAllowedError" || name === "AbortError") {
      return "Nothing was saved: the passkey request was canceled, or no passkey was chosen.";
    }
    if (name === "InvalidStateError" || name === "NotFoundError") {
      return "Nothing was saved: no passkey for this site is available on this device.";
    }
    if (name === "SecurityError") {
      return "Nothing was saved: passkeys work only on a secure (https) page, and this page is not one.";
    }
    if (name === "NotSupportedError") {
      return "Nothing was saved: this browser cannot use passkeys.";
    }
    return "Nothing was saved: the passkey request failed.";
  }
  function requestOptions(json, timeout) {
    var o = json && json.publicKey ? json.publicKey : json;
    if (!o || typeof o.challenge !== "string") throw new Error("options");
    var options = {
      challenge: unb64url(o.challenge),
      timeout: typeof o.timeout === "number" && o.timeout > 0 ? o.timeout : timeout,
    };
    if (typeof o.rpId === "string") options.rpId = o.rpId;
    if (typeof o.userVerification === "string") options.userVerification = o.userVerification;
    if (Array.isArray(o.allowCredentials)) {
      options.allowCredentials = o.allowCredentials.map(function (c) {
        var d = { type: c.type || "public-key", id: unb64url(c.id) };
        if (Array.isArray(c.transports)) d.transports = c.transports;
        return d;
      });
    }
    return options;
  }
  function confirmAndSubmit(form, submitter) {
    var button = submitButton(form, submitter);
    var timeout = 120000;
    var started = 0;
    var done = function (text, alert) {
      pending && pending.delete(form);
      form.removeAttribute("aria-busy");
      var target = form.isConnected ? form : document.getElementById(form.id);
      say(target || form, text, alert);
      var b = target && target !== form ? submitButton(target, null) : button;
      if (b && b.isConnected) b.focus();
    };
    var challengeUrl = sameOrigin(form.getAttribute("data-ui-passkey"));
    var actionUrl = sameOrigin(form.getAttribute("action") || "");
    if (!challengeUrl || !actionUrl) {
      return done("Nothing was saved: this form's passkey check is not on this site, and this page sends it nowhere else.", true);
    }
    if (!window.isSecureContext) {
      return done("Nothing was saved: passkeys work only on a secure (https) page, and this page is not one.", true);
    }
    if (!window.PublicKeyCredential || !navigator.credentials || typeof navigator.credentials.get !== "function") {
      return done("Nothing was saved: this browser cannot use passkeys.", true);
    }
    var asked = fields(form, submitter);
    if (!asked) return done("Nothing was saved: a form with a file cannot be confirmed by a passkey.", true);
    var reserved = false;
    asked.forEach(function (_, key) { if (key.indexOf(RESERVED) === 0) reserved = true; });
    if (reserved) return done("Nothing was saved: a field's name starts with “passkey-”, which is kept for the passkey.", true);
    var body = asked.toString();
    // The challenge is bound to the address written: the host digests this path with the fields.
    var target = new URL(actionUrl);
    var challenged = new URLSearchParams(body);
    challenged.append("passkey-action", target.pathname + target.search);
    var stage = "challenge";
    shellFetch(challengeUrl, {
      method: "POST",
      credentials: "same-origin",
      redirect: "manual",
      headers: { "Content-Type": "application/x-www-form-urlencoded", Accept: "application/json" },
      body: challenged.toString(),
    }).then(function (response) {
      if (moved(response)) {
        stage = "told";
        throw new Error("Nothing was saved: the site sent this page to another address instead of starting the passkey check. You may need to sign in again.");
      }
      if (!response.ok) {
        stage = "told";
        throw new Error("Nothing was saved: the site would not start the passkey check (status " + response.status + ").");
      }
      return response.json().catch(function () {
        stage = "told";
        throw new Error("Nothing was saved: the site's passkey check answered something this page cannot read.");
      });
    }).then(function (json) {
      var options;
      try {
        options = requestOptions(json, timeout);
      } catch (err) {
        stage = "told";
        throw new Error("Nothing was saved: the site's passkey check answered something this page cannot read.");
      }
      timeout = options.timeout;
      stage = "dialog";
      started = Date.now();
      return navigator.credentials.get({ publicKey: options });
    }).then(function (credential) {
      stage = "submit";
      if (!credential || !credential.response) {
        stage = "told";
        throw new Error("Nothing was saved: the passkey request was canceled, or no passkey was chosen.");
      }
      // The fields were fixed at the press: a value changed while the dialog was open is not
      // sent under this assertion.
      var now = fields(form, submitter);
      if (!form.isConnected || !now || now.toString() !== body) {
        stage = "told";
        throw new Error("Nothing was saved: the form changed while your passkey was asked for. Check it and save again.");
      }
      var r = credential.response;
      var sent = new URLSearchParams(body);
      sent.append("passkey-id", b64url(credential.rawId));
      sent.append("passkey-client-data", b64url(r.clientDataJSON));
      sent.append("passkey-authenticator-data", b64url(r.authenticatorData));
      sent.append("passkey-signature", b64url(r.signature));
      sent.append("passkey-user-handle", r.userHandle ? b64url(r.userHandle) : "");
      credential = null;
      r = null;
      // From here the assertion is out: whether the host saved is known only from its answer.
      stage = "sent";
      return shellFetch(actionUrl, {
        method: "POST",
        credentials: "same-origin",
        redirect: "manual",
        headers: { "Content-Type": "application/x-www-form-urlencoded", Accept: "text/html" },
        body: sent.toString(),
      });
    }).then(function (response) {
      stage = "told";
      if (moved(response)) {
        throw new Error("Nothing was confirmed as saved: the site sent this page to another address instead of answering. You may need to sign in again; reload the page to check.");
      }
      var code = response.status;
      if (code >= 500 || (!response.ok && code < 400)) {
        throw new Error("It is not known whether this was saved: the site had an error (status " + code + "). Reload the page to check.");
      }
      var ok = response.ok;
      // A success or a 4xx refusal speaks with its own HTML: its [data-ui-said] text is said, and
      // a form[data-ui-passkey] with this form's id (carrying what the person entered) replaces
      // the form. Without them, the built-in sentence, and the form stays as it is.
      return response.text().then(function (html) {
        var doc = new DOMParser().parseFromString(html, "text/html");
        var said = doc.querySelector("[data-ui-said]");
        var fresh = form.id ? doc.getElementById(form.id) : null;
        if (fresh && fresh.matches && fresh.matches("form[data-ui-passkey]") && form.isConnected) {
          var node = document.importNode(fresh, true);
          form.replaceWith(node);
          if (window.htmx && typeof window.htmx.process === "function") window.htmx.process(node);
        }
        var text = said && said.textContent.trim();
        done(text || (ok ? "Saved." : refusalOf(code)), !ok);
      }, function () {
        throw new Error(ok
          ? "It is not known whether this was saved: the site's answer broke off. Reload the page to check."
          : refusalOf(code));
      });
    }).catch(function (err) {
      if (stage === "told") return done(err.message, true);
      if (stage === "dialog") return done(failureOf(err, started, timeout), true);
      if (stage === "sent") return done("It is not known whether this was saved: the connection was lost before the site answered. Reload the page to check.", true);
      return done("Nothing was saved: the site could not be reached.", true);
    });
  }
  document.addEventListener("submit", function (e) {
    var form = e.target;
    if (!form || !form.matches || !form.matches("form[data-ui-passkey]")) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (pending ? pending.has(form) : form.getAttribute("aria-busy") === "true") return;
    if (pending) pending.add(form);
    form.setAttribute("aria-busy", "true");
    confirmAndSubmit(form, e.submitter);
  });
})();

})();
