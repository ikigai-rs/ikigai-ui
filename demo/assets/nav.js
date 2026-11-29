// The shell composes the same header on every page. Mark the exact destination
// here, without making the links depend on JavaScript for navigation.
(() => {
  const nav = document.querySelector('header nav[aria-label="Site"]');
  if (!nav) return;
  const current = window.location.pathname;
  for (const link of nav.querySelectorAll("a")) {
    if (link.pathname === current || (current === "/" && link.hasAttribute("data-home-link"))) {
      link.setAttribute("aria-current", "page");
      break;
    }
  }
})();
