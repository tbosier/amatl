(() => {
  "use strict";
  const root = document.documentElement;
  root.classList.add("js");
  const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

  /* Animations ---------------------------------------------------------- */
  function player(fig) {
    const frames = [...fig.querySelectorAll(":scope > .stage > .frame")];
    const n = frames.length;
    if (n < 2) return null;
    const dur = Math.max(0, +fig.dataset.duration || 320);
    const hold = Math.max(400, +fig.dataset.hold || 2400);
    const kind = fig.dataset.transition || "fade";
    fig.style.setProperty("--dur", (still() ? 0 : dur) + "ms");
    const ctl = fig.querySelector(":scope > .ctl");
    const [back, play, next] = ["back", "play", "next"].map(c => ctl.querySelector("." + c));
    const dots = [...ctl.querySelectorAll(".tally i")];
    const count = ctl.querySelector(".count");
    let i = 0, timer = 0, playing = false;

    function scaleOf(el) {
      const svg = el.ownerSVGElement;
      if (!svg || !svg.viewBox.baseVal || !svg.viewBox.baseVal.width) return 1;
      return svg.getBoundingClientRect().width / svg.viewBox.baseVal.width;
    }

    function morph(from, to) {
      const before = new Map();
      from.querySelectorAll("[data-key]").forEach(e => { const r = e.getBoundingClientRect(); if (r.width || r.height) before.set(e.dataset.key, r); });
      return () => {
        to.querySelectorAll("[data-key]").forEach(e => {
          const b = e.getBoundingClientRect();
          if (!b.width && !b.height) return;
          const a = before.get(e.dataset.key);
          if (!a) {
            e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: dur, easing: "ease-out" });
            return;
          }
          const k = scaleOf(e);
          const dx = (a.left - b.left) / k, dy = (a.top - b.top) / k;
          const sx = b.width > 0.5 ? a.width / b.width : 1, sy = b.height > 0.5 ? a.height / b.height : 1;
          if (Math.abs(dx) < 0.2 && Math.abs(dy) < 0.2 && Math.abs(sx - 1) < 0.01 && Math.abs(sy - 1) < 0.01) return;
          e.animate(
            [{ transformOrigin: "0 0", transform: `translate(${dx}px,${dy}px) scale(${sx},${sy})` },
             { transformOrigin: "0 0", transform: "none" }],
            { duration: dur, easing: "cubic-bezier(.2,.7,.2,1)" });
        });
      };
    }

    function show(j, user) {
      j = Math.max(0, Math.min(n - 1, j));
      const from = frames[i], to = frames[j];
      const after = j !== i && kind === "morph" && !still() ? morph(from, to) : null;
      frames.forEach((f, k) => {
        f.classList.toggle("on", k === j);
        f.classList.toggle("past", k < j);
        f.setAttribute("aria-hidden", k === j ? "false" : "true");
        f.inert = k !== j;
      });
      if (after) after();
      if (kind === "highlight" && j !== i && !still()) {
        const had = new Set([...from.querySelectorAll("[data-key]")].map(e => e.dataset.key));
        to.querySelectorAll("[data-key]").forEach(e => { if (!had.has(e.dataset.key)) { e.classList.remove("hl"); void e.getBoundingClientRect(); e.classList.add("hl"); } });
      }
      i = j;
      dots.forEach((d, k) => { d.className = k === i ? "on" : k < i ? "done" : ""; });
      count.textContent = `${i + 1} / ${n}`;
      back.disabled = i === 0;
      next.disabled = i === n - 1;
      if (user) stop();
    }
    function tick() { if (i >= n - 1) { stop(); return; } show(i + 1, false); timer = setTimeout(tick, hold); }
    function start() {
      if (i >= n - 1) show(0, false);
      playing = true; play.textContent = "Pause"; play.setAttribute("aria-pressed", "true");
      clearTimeout(timer); timer = setTimeout(tick, hold);
    }
    function stop() { playing = false; clearTimeout(timer); play.textContent = "Play"; play.setAttribute("aria-pressed", "false"); }

    back.addEventListener("click", () => show(i - 1, true));
    next.addEventListener("click", () => show(i + 1, true));
    play.addEventListener("click", () => (playing ? stop() : start()));
    fig.addEventListener("keydown", e => {
      if (e.target.closest("button") && (e.key === " " || e.key === "Enter")) return;
      if (e.key === "ArrowRight") { show(i + 1, true); e.preventDefault(); e.stopPropagation(); }
      else if (e.key === "ArrowLeft") { show(i - 1, true); e.preventDefault(); e.stopPropagation(); }
    });
    show(0, false);
    if (fig.dataset.autoplay === "true" && !still() && "IntersectionObserver" in window) {
      new IntersectionObserver(es => es.forEach(en => { if (en.isIntersecting && !playing && i === 0) start(); else if (!en.isIntersecting && playing) stop(); }), { threshold: 0.6 }).observe(fig);
    }
    return { show: j => show(j, true), get i() { return i; }, n };
  }
  const players = new Map();
  document.querySelectorAll("figure.anim").forEach(f => { const p = player(f); if (p) players.set(f, p); });

  /* Decks ---------------------------------------------------------------- */
  const deck = document.querySelector(".deck");
  if (!deck) return;
  const slides = [...deck.querySelectorAll(":scope > .slide")];
  const notes = document.querySelector(".notes-panel");
  const toggle = document.querySelector(".deckbar .mode");
  const notesBtn = document.querySelector(".deckbar .shownotes");
  let s = 0, step = 0;
  const steps = el => [...el.querySelectorAll(".step")];
  // `#3` or `#3.2` is a slide and step. Any other hash is an id, as a
  // cross-reference writes it: go to the slide that holds it, fully shown.
  const fromHash = () => {
    const m = /^#(\d+)(?:\.(\d+))?$/.exec(location.hash);
    if (m) return [Math.min(slides.length, Math.max(1, +m[1])) - 1, +(m[2] || 0)];
    let t = null;
    try { t = location.hash.length > 1 ? document.getElementById(decodeURIComponent(location.hash.slice(1))) : null; } catch (_) { t = null; }
    const k = t ? slides.indexOf(t.closest(".slide")) : -1;
    if (k < 0) return null;
    // A target inside an animation frame: show that frame.
    const fr = t.closest(".frame"), fig = fr && fr.closest("figure.anim"), p = fig && players.get(fig);
    if (p) p.show([...fig.querySelectorAll(":scope > .stage > .frame")].indexOf(fr));
    return [k, steps(slides[k]).length];
  };

  function render(enter) {
    slides.forEach((el, k) => { el.classList.toggle("on", k === s); el.setAttribute("aria-hidden", k === s || !deck.classList.contains("present") ? "false" : "true"); });
    steps(slides[s]).forEach((el, k) => { el.classList.toggle("shown", k < step); el.classList.toggle("enter", enter && k === step - 1); });
    const src = slides[s].querySelector(".slide-notes-src");
    if (notes) notes.innerHTML = src ? src.innerHTML : "<p>No notes for this slide.</p>";
    const h = `#${s + 1}` + (step ? `.${step}` : "");
    if (location.hash !== h) history.replaceState(null, "", h);
    document.title = `${s + 1}/${slides.length} · ${deck.dataset.title}`;
  }
  function go(d) {
    if (!deck.classList.contains("present")) return;
    // Animation frames come first, as in the PDF and PowerPoint, where each
    // frame is its own slide.
    const fig = slides[s].querySelector("figure.anim");
    const p = fig && players.get(fig);
    if (p && (d > 0 ? p.i < p.n - 1 : p.i > 0)) { p.show(p.i + d); return; }
    const k = steps(slides[s]).length;
    if (d > 0) { if (step < k) { step++; render(true); return; } if (s < slides.length - 1) { s++; step = 0; render(false); } }
    else { if (step > 0) { step--; render(false); return; } if (s > 0) { s--; step = steps(slides[s]).length; const f = slides[s].querySelector("figure.anim"), q = f && players.get(f); if (q) q.show(q.n - 1); render(false); } }
  }
  function mode(present) {
    deck.classList.toggle("present", present);
    toggle.textContent = present ? "All slides" : "Present";
    if (!present) { notes && notes.classList.remove("open"); slides[s].scrollIntoView({ block: "center" }); }
    render(false);
  }
  toggle.addEventListener("click", () => mode(!deck.classList.contains("present")));
  notesBtn?.addEventListener("click", () => { notes.classList.toggle("open"); notesBtn.setAttribute("aria-pressed", notes.classList.contains("open")); });
  document.addEventListener("keydown", e => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.target.closest("input,textarea,select")) return;
    if (!deck.classList.contains("present")) { if (e.key === "p" || e.key === "P") mode(true); return; }
    const k = e.key;
    if (["ArrowRight", "PageDown", " ", "Enter"].includes(k) && !e.target.closest("button,summary,a")) { go(1); e.preventDefault(); }
    else if (["ArrowLeft", "PageUp", "Backspace"].includes(k)) { go(-1); e.preventDefault(); }
    else if (k === "Home") { s = 0; step = 0; render(false); }
    else if (k === "End") { s = slides.length - 1; step = steps(slides[s]).length; render(false); }
    else if (k === "n" || k === "N") notesBtn?.click();
    else if (k === "Escape") mode(false);
    else if (k === "f" || k === "F") { if (!document.fullscreenElement) root.requestFullscreen?.(); else document.exitFullscreen?.(); }
  });
  let x0 = null;
  deck.addEventListener("touchstart", e => { x0 = e.touches[0].clientX; }, { passive: true });
  deck.addEventListener("touchend", e => { if (x0 === null) return; const dx = e.changedTouches[0].clientX - x0; if (Math.abs(dx) > 40) go(dx < 0 ? 1 : -1); x0 = null; });
  window.addEventListener("hashchange", () => { const h = fromHash(); if (h) { [s, step] = h; step = Math.min(step, steps(slides[s]).length); render(false); } });
  const h = fromHash();
  if (h) { [s, step] = h; step = Math.min(step, steps(slides[s]).length); }
  mode(true);
})();
