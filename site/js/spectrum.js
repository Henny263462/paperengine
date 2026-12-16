// 64-band spectrum illustration. Synthetic signal, no microphone access.
(function () {
  "use strict";

  var canvas = document.getElementById("spectrum");
  if (!canvas || !canvas.getContext) return;
  var ctx = canvas.getContext("2d");
  var BANDS = 64;
  var levels = new Float32Array(BANDS);
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var visible = false;
  var raf = 0;
  var w = 0;
  var h = 0;

  function resize() {
    var dpr = Math.min(window.devicePixelRatio || 1, 2);
    var r = canvas.getBoundingClientRect();
    var style = getComputedStyle(canvas);
    var padTop = parseFloat(style.paddingTop) || 0;
    w = Math.max(1, Math.round(r.width * dpr));
    h = Math.max(1, Math.round((r.height - padTop) * dpr));
    canvas.width = w;
    canvas.height = h;
  }

  // A plausible music-like spectrum: bass heavy, with a beat and moving partials.
  function target(i, t) {
    var x = i / (BANDS - 1);
    var beat = Math.pow(0.5 + 0.5 * Math.sin(t * 7.4), 6);
    var base = 0.82 * Math.exp(-x * 2.6) + 0.08;
    var partial = 0.28 * Math.pow(0.5 + 0.5 * Math.sin(i * 0.55 + t * 2.1), 3);
    var wobble = 0.12 * Math.sin(i * 1.7 + t * 5.3) * Math.sin(t * 1.3 + i * 0.2);
    var v = base * (0.55 + 0.45 * beat) + partial * (1 - x * 0.6) + wobble;
    return Math.max(0.03, Math.min(1, v));
  }

  function draw(t) {
    ctx.clearRect(0, 0, w, h);
    var gap = Math.max(2, Math.round(w / BANDS * 0.32));
    var bw = (w - gap * (BANDS - 1)) / BANDS;
    var grad = ctx.createLinearGradient(0, h, 0, 0);
    grad.addColorStop(0, "rgba(217, 119, 6, 0.95)");
    grad.addColorStop(0.55, "rgba(240, 162, 74, 0.9)");
    grad.addColorStop(1, "rgba(255, 236, 214, 0.95)");
    ctx.fillStyle = grad;
    for (var i = 0; i < BANDS; i++) {
      var goal = target(i, t);
      var k = goal > levels[i] ? 0.45 : 0.08;
      levels[i] += (goal - levels[i]) * k;
      var bh = Math.max(2, levels[i] * h);
      var x = i * (bw + gap);
      ctx.fillRect(x, h - bh, bw, bh);
    }
  }

  function frame(ms) {
    raf = 0;
    draw(ms / 1000);
    if (visible && !document.hidden) raf = requestAnimationFrame(frame);
  }

  function start() {
    if (reduce || raf || !visible || document.hidden) return;
    raf = requestAnimationFrame(frame);
  }

  function stop() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
  }

  resize();
  for (var i = 0; i < BANDS; i++) levels[i] = target(i, 1.1);
  draw(1.1);

  window.addEventListener("resize", function () {
    resize();
    draw(performance.now() / 1000);
  });
  document.addEventListener("visibilitychange", function () {
    if (document.hidden) stop();
    else start();
  });
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(function (entries) {
      visible = entries[0].isIntersecting;
      if (visible) start();
      else stop();
    }).observe(canvas);
  }
})();
