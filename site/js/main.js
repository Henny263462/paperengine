// Links from config, nav state, scroll reveal, theme switcher.
(function () {
  "use strict";

  var cfg = window.PE_CONFIG || {};
  var base = "https://github.com/" + cfg.owner + "/" + cfg.repo;
  var links = {
    repo: base,
    releases: base + "/releases",
    download: base + "/releases/latest/download/" + (cfg.installer || "PaperEngine-Setup.exe"),
    issues: base + "/issues",
    license: base + "/blob/main/LICENSE",
  };

  document.querySelectorAll("[data-link]").forEach(function (a) {
    var url = links[a.getAttribute("data-link")];
    if (!url) return;
    a.href = url;
    if (a.getAttribute("data-link") !== "download") a.rel = "noopener";
  });

  // Nav gets a solid background once the page scrolls.
  var nav = document.getElementById("nav");
  function onScroll() {
    nav.classList.toggle("is-solid", window.scrollY > 24);
  }
  onScroll();
  window.addEventListener("scroll", onScroll, { passive: true });

  // Fade sections in as they enter the viewport.
  var items = document.querySelectorAll(".reveal");
  if ("IntersectionObserver" in window) {
    var io = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (e) {
          if (!e.isIntersecting) return;
          e.target.classList.add("is-in");
          io.unobserve(e.target);
        });
      },
      { rootMargin: "0px 0px -8% 0px", threshold: 0.08 }
    );
    items.forEach(function (el) { io.observe(el); });
  } else {
    items.forEach(function (el) { el.classList.add("is-in"); });
  }

  // Theme switcher for the UI mock.
  var mock = document.getElementById("app-mock");
  var buttons = document.querySelectorAll(".seg button");
  function select(btn) {
    buttons.forEach(function (b) {
      var on = b === btn;
      b.setAttribute("aria-checked", on ? "true" : "false");
      b.tabIndex = on ? 0 : -1;
    });
    mock.setAttribute("data-theme", btn.getAttribute("data-theme"));
  }
  buttons.forEach(function (b, i) {
    b.tabIndex = i === 0 ? 0 : -1;
    b.addEventListener("click", function () { select(b); });
    b.addEventListener("keydown", function (e) {
      var dir = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
      if (!dir) return;
      e.preventDefault();
      var next = buttons[(i + dir + buttons.length) % buttons.length];
      select(next);
      next.focus();
    });
  });
})();
