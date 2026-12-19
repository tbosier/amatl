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
    const dur = Math.max(0, +(fig.dataset.duration ?? 320));
    const hold = Math.max(400, +fig.dataset.hold || 2400);
    const kind = fig.dataset.transition || "fade";
    fig.style.setProperty("--dur", (still() ? 0 : dur) + "ms");
    const ctl = fig.querySelector(":scope > .ctl");
    const [back, play, next] = ["back", "play", "next"].map(c => ctl.querySelector("." + c));
    const dots = [...ctl.querySelectorAll(".tally i")];
    const count = ctl.querySelector(".count");
    let i = 0, timer = 0, playing = false;

    /* Morph. Each keyed mark goes from where it is on screen now, which may
       be halfway through an earlier move, to its place in the next frame.
       Marks without a partner fade in or out. The corners of chart lines move
       one by one, so a line changes shape along with the points on it. */
    let live = [], raf = 0;

    const coords = d => { const v = d.match(/-?[\d.]+/g).map(Number), p = []; for (let k = 0; k < v.length; k += 2) p.push([v[k], v[k + 1]]); return p; };
    const write = (p, z) => "M" + p.map(([x, y]) => x.toFixed(2) + " " + y.toFixed(2)).join("L") + z;
    /* A path as its commands with the numbers taken out, so two paths with
       the same commands can move one into the other number by number. */
    const shape = d => d.replace(/-?[\d.]+/g, "#");
    const fill = (tpl, from, to, t) => { let k = 0; const v = from.flatMap(([x, y], j) => [x + (to[j][0] - x) * t, y + (to[j][1] - y) * t]); return tpl.replace(/#/g, () => +v[k++].toFixed(3)); };

    /* Where marks are now: boxes and corners in screen pixels. */
    function poses(els) {
      const svgs = new Map(), out = new Map();
      for (const e of els) {
        const svg = e.ownerSVGElement;
        if (svg && !svgs.has(svg)) {
          const r = svg.getBoundingClientRect();
          svgs.set(svg, { x: r.left, y: r.top, w: r.width, k: r.width / (svg.viewBox.baseVal.width || r.width || 1) });
        }
        const at = svg ? svgs.get(svg) : { k: 1 };
        const box = e.getBoundingClientRect();
        if (svg ? !at.w : !box.width && !box.height) continue;
        const css = getComputedStyle(e);
        const q = { e, at, box, op: +css.opacity, fill: css.fill, text: e.localName === "text" };
        // Other paths, alone or as the parts of a keyed group such as an
        // arrow, keep their own corners, so an arrow that turns can turn.
        const parts = e.localName === "path" ? [e] : e.localName === "g" ? [...e.children] : [];
        if (parts.length && parts.every(c => c.localName === "path" && c.getAttribute("d"))) {
          q.parts = parts.map(c => { const d = c.getAttribute("d"); return { e: c, d, tpl: shape(d), pts: coords(d).map(([x, y]) => [x * at.k + at.x, y * at.k + at.y]) }; });
        }
        if (e.localName === "path" && /^(line|band):/.test(e.dataset.key)) {
          const run = live.find(l => l.e === e && l.ids);
          q.d = run ? run.d : e.getAttribute("d");
          q.ids = run ? run.ids : e.dataset.corners ? e.dataset.corners.split(" ") : null;
          q.pts = (run ? run.now : coords(q.d)).map(([x, y]) => [x * at.k + at.x, y * at.k + at.y]);
        }
        out.set(e, q);
      }
      return out;
    }
    /* Two charts in one frame can use the same key: count the repeats. */
    const byKey = m => {
      const out = new Map();
      for (const q of m.values()) { let k = q.e.dataset.key, n = 1; while (out.has(k)) k = q.e.dataset.key + "\n" + ++n; out.set(k, q); }
      return out;
    };

    /* Give two lines the same number of corners without changing how either
       looks: put both on one scale and cut each where the other has a corner.
       Corners that are the same data point share a place on that scale. */
    function pair(a, b) {
      const rising = u => u.every((v, k) => !k || v > u[k - 1]);
      const count = p => p.map((_, k) => k), share = p => p.map((_, k) => k / Math.max(1, p.length - 1));
      let u = null, v = null;
      if (a.ids && b.ids) {
        const where = new Map(a.ids.map((id, k) => [id, k]).filter(x => x[0] !== null));
        const hit = b.ids.map(id => (where.has(id) ? where.get(id) : -1));
        const same = hit.map((h, k) => [k, h]).filter(x => x[1] >= 0);
        if (same.length && rising(same.map(x => x[1]))) {
          u = count(a.pts);
          let next = 0;
          v = hit.map((h, k) => {
            if (h >= 0) { next++; return h; }
            const before = same[next - 1], after = same[next];
            if (!before) return after[1] + k - after[0];
            if (!after) return before[1] + k - before[0];
            return before[1] + (after[1] - before[1]) * (k - before[0]) / (after[0] - before[0]);
          });
        }
      }
      if (!u) {
        const xs = p => p.map(c => c[0]);
        if (a.pts.length === b.pts.length) u = v = count(a.pts);
        else if (rising(xs(a.pts)) && rising(xs(b.pts))) { u = xs(a.pts); v = xs(b.pts); }
        else { u = share(a.pts); v = share(b.pts); }
      }
      const all = [...new Set([...u, ...v])].sort((x, y) => x - y);
      const cut = (w, p) => {
        let k = 0;
        return all.map(t => {
          while (k < w.length - 1 && w[k + 1] <= t) k++;
          if (t <= w[0] || k === w.length - 1) return p[k];
          const f = (t - w[k]) / (w[k + 1] - w[k]);
          return [p[k][0] + (p[k + 1][0] - p[k][0]) * f, p[k][1] + (p[k + 1][1] - p[k][1]) * f];
        });
      };
      const names = new Map(v.map((t, k) => [t, b.ids ? b.ids[k] : k]));
      return { from: cut(u, a.pts), to: cut(v, b.pts), ids: all.map(t => (names.has(t) ? names.get(t) : null)) };
    }

    function drawLines() {
      let more = false;
      for (const l of live) {
        if (l.parts) {
          const t = l.run.effect.getComputedTiming().progress;
          if (t === null) { l.parts.forEach(c => c.e.setAttribute("d", c.d)); l.parts = null; continue; }
          l.parts.forEach(c => c.e.setAttribute("d", fill(c.tpl, c.from, c.to, t)));
          more = true;
          continue;
        }
        if (!l.ids) continue;
        const t = l.run.effect.getComputedTiming().progress;
        if (t === null) { l.e.setAttribute("d", l.d); l.ids = null; continue; }
        l.now = l.from.map(([x, y], k) => [x + (l.to[k][0] - x) * t, y + (l.to[k][1] - y) * t]);
        l.e.setAttribute("d", write(l.now, l.d.endsWith("Z") ? "Z" : ""));
        more = true;
      }
      raf = more ? requestAnimationFrame(drawLines) : 0;
    }
    function halt() {
      cancelAnimationFrame(raf);
      for (const l of live) { l.run.cancel(); if (l.ids) l.e.setAttribute("d", l.d); if (l.parts) l.parts.forEach(c => c.e.setAttribute("d", c.d)); }
      live = [];
    }

    /* Run one mark from pose `a` (none: fade in) to its resting pose `b`. */
    function send(a, b, leaving) {
      const p = {}, q = {}, l = { e: b.e, leaving };
      const op = a ? a.op : 0, end = leaving ? 0 : b.op;
      if (op !== end || leaving) { p.opacity = op; q.opacity = end; }
      if (leaving) p.visibility = q.visibility = "visible";
      if (a && a.fill !== b.fill) { p.fill = a.fill; q.fill = b.fill; }
      if (a && a.pts && b.pts) {
        const local = c => c.map(([x, y]) => [(x - b.at.x) / b.at.k, (y - b.at.y) / b.at.k]);
        const m = pair(a, b);
        const from = local(m.from), to = local(m.to);
        if (from.some(([x, y], k) => Math.abs(x - to[k][0]) > 0.05 || Math.abs(y - to[k][1]) > 0.05)) Object.assign(l, { from, to, now: from, ids: m.ids, d: b.d });
      } else if (a && a.parts && b.parts) {
        // Same commands: move the corners. Otherwise the new mark fades in,
        // since stretching a box cannot turn one shape into another.
        const same = a.parts.length === b.parts.length && a.parts.every((c, k) => c.tpl === b.parts[k].tpl);
        if (!same) { if (op === end) { p.opacity = 0; q.opacity = end; } }
        else {
          const local = c => c.map(([x, y]) => [(x - b.at.x) / b.at.k, (y - b.at.y) / b.at.k]);
          const parts = b.parts.map((c, k) => ({ e: c.e, d: c.d, tpl: c.tpl, from: local(a.parts[k].pts), to: local(c.pts) }));
          if (parts.some(c => c.from.some(([x, y], k) => Math.abs(x - c.to[k][0]) > 1e-3 || Math.abs(y - c.to[k][1]) > 1e-3))) l.parts = parts;
        }
      } else if (a && b.e.localName === "rect") {
        // By its own size, so a bar can shrink to nothing.
        const A = a.box, B = b.box, g = b.e;
        const own = { x: g.x.baseVal.value, y: g.y.baseVal.value, width: g.width.baseVal.value, height: g.height.baseVal.value };
        const by = { x: A.left - B.left, y: A.top - B.top, width: A.width - B.width, height: A.height - B.height };
        for (const n in own) {
          if (Math.abs(by[n]) < 0.2) continue;
          const v = own[n] + by[n] / b.at.k;
          p[n] = (n === "width" || n === "height" ? Math.max(0, v) : v) + "px";
          q[n] = own[n] + "px";
        }
      } else if (a) {
        const A = a.box, B = b.box;
        // Letters keep their shape and move by their middle.
        const sx = b.text || B.width <= 0.5 ? 1 : A.width / B.width, sy = b.text || B.height <= 0.5 ? 1 : A.height / B.height;
        const dx = (A.left - B.left + (b.text ? (A.width - B.width) / 2 : 0)) / b.at.k, dy = (A.top - B.top) / b.at.k;
        if (Math.abs(dx) >= 0.2 || Math.abs(dy) >= 0.2 || Math.abs(sx - 1) >= 0.01 || Math.abs(sy - 1) >= 0.01) {
          p.transformOrigin = q.transformOrigin = "0 0";
          p.transform = `translate(${dx}px,${dy}px) scale(${sx},${sy})`;
          q.transform = "none";
        }
      }
      if (!l.ids && !l.parts && !Object.keys(p).length) return;
      l.run = b.e.animate([p, q], { duration: dur, easing: "cubic-bezier(.2,.7,.2,1)" });
      live.push(l);
    }

    function morph(from, to, swap) {
      const keyed = f => f.querySelectorAll("[data-key]");
      const was = byKey(poses(live.filter(l => l.leaving && l.run.playState === "running").map(l => l.e)));
      byKey(poses(keyed(from))).forEach((q, k) => was.set(k, q));
      halt();
      swap();
      const now = byKey(poses(keyed(to)));
      const gone = [...was].filter(([k]) => !now.has(k)).map(x => x[1]);
      const rest = poses(gone.map(q => q.e));
      now.forEach((b, k) => send(was.get(k) || was.get(b.e.dataset.key), b, false));
      gone.forEach(a => { const b = rest.get(a.e); if (b) send(a, b, true); });
      drawLines();
    }

    function show(j, user) {
      j = Math.max(0, Math.min(n - 1, j));
      const from = frames[i], to = frames[j];
      const swap = () => frames.forEach((f, k) => {
        f.classList.toggle("on", k === j);
        f.classList.toggle("past", k < j);
        f.setAttribute("aria-hidden", k === j ? "false" : "true");
        f.inert = k !== j;
      });
      if (j !== i && kind === "morph" && !still()) morph(from, to, swap);
      else if (j !== i || !to.classList.contains("on")) { halt(); swap(); }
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
    // Autoplay starts when the figure is in view and not inside a reveal
    // that has yet to appear; a deck calls `auto` again when one appears.
    let seen = false;
    const auto = () => {
      if (fig.closest(".present .step:not(.shown)")) { if (playing) stop(); return; }
      if (seen && !playing && i === 0 && fig.dataset.autoplay === "true" && !still()) start();
    };
    if (fig.dataset.autoplay === "true" && "IntersectionObserver" in window) {
      new IntersectionObserver(es => es.forEach(en => { seen = en.isIntersecting; if (seen) auto(); else if (playing) stop(); }), { threshold: 0.6 }).observe(fig);
    }
    return { show: j => show(j, true), get i() { return i; }, n, auto, fig };
  }
  const players = new Map();
  document.querySelectorAll("figure.anim").forEach(f => { const p = player(f); if (p) players.set(f, p); });

  /* A link to a label inside an animation frame shows that frame, in
     articles and decks alike. Frames inside frames open from the outside. */
  const target = () => {
    try { return location.hash.length > 1 ? document.getElementById(decodeURIComponent(location.hash.slice(1))) : null; } catch (_) { return null; }
  };
  function showTarget(t) {
    const chain = [];
    for (let fr = t.closest(".frame"); fr; fr = fr.parentNode.closest(".frame")) chain.unshift(fr);
    for (const fr of chain) {
      const fig = fr.closest("figure.anim"), p = fig && players.get(fig);
      if (p) p.show([...fig.querySelectorAll(":scope > .stage > .frame")].indexOf(fr));
    }
    return chain.length > 0;
  }

  /* Decks ---------------------------------------------------------------- */
  const deck = document.querySelector(".deck");
  if (!deck) {
    const open = () => { const t = target(); if (t && showTarget(t)) t.scrollIntoView({ block: "center" }); };
    window.addEventListener("hashchange", open);
    open();
    return;
  }
  const slides = [...deck.querySelectorAll(":scope > .slide")];
  const notes = document.querySelector(".notes-panel");
  const toggle = document.querySelector(".deckbar .mode");
  const notesBtn = document.querySelector(".deckbar .shownotes");
  let s = 0, step = 0;
  const steps = el => [...el.querySelectorAll(".step")];
  // The reveal an element appears with on slide k: 0 for none, else the
  // number of its innermost reveal.
  const layer = (k, el) => { const st = el.closest(".step"); return st ? steps(slides[k]).indexOf(st) + 1 : 0; };
  // `#3` or `#3.2` is a slide and step. Any other hash is an id, as a
  // cross-reference writes it: go to the slide that holds it, at the step
  // where it appears, with what comes after it still to come.
  const fromHash = () => {
    const m = /^#(\d+)(?:\.(\d+))?$/.exec(location.hash);
    if (m) return [Math.min(slides.length, Math.max(1, +m[1])) - 1, +(m[2] || 0)];
    const t = target();
    const k = t ? slides.indexOf(t.closest(".slide")) : -1;
    if (k < 0) return null;
    const l = layer(k, t);
    anims(k).forEach(p => { const at = layer(k, p.fig.parentNode); if (at !== l) p.show(at < l ? p.n - 1 : 0); });
    showTarget(t);
    return [k, l];
  };

  function render(enter) {
    slides.forEach((el, k) => { el.classList.toggle("on", k === s); el.setAttribute("aria-hidden", k === s || !deck.classList.contains("present") ? "false" : "true"); });
    steps(slides[s]).forEach((el, k) => { el.classList.toggle("shown", k < step); el.classList.toggle("enter", enter && k === step - 1); });
    anims(s).forEach(p => p.auto());
    const src = slides[s].querySelector(".slide-notes-src");
    if (notes) notes.innerHTML = src ? src.innerHTML : "<p>No notes for this slide.</p>";
    const h = `#${s + 1}` + (step ? `.${step}` : "");
    if (location.hash !== h) history.replaceState(null, "", h);
    document.title = `${s + 1}/${slides.length} · ${deck.dataset.title}`;
  }
  // The animations on slide k, or only those that appear with step l (0:
  // the ones outside every reveal) and are not in a frame off show.
  const anims = (k, l) => [...slides[k].querySelectorAll("figure.anim")]
    .filter(f => players.has(f) && (l === undefined || (layer(k, f.parentNode) === l && !f.parentNode.closest(".frame:not(.on)"))))
    .map(f => players.get(f));
  // How many frames hold an animation: one inside a frame plays before the
  // animation around it moves on.
  const depth = p => { let d = 0; for (let fr = p.fig.parentNode.closest(".frame"); fr; fr = fr.parentNode.closest(".frame")) d++; return d; };
  const enter = (k, last) => anims(k).forEach(p => p.show(last ? p.n - 1 : 0));
  function go(d) {
    if (!deck.classList.contains("present")) return;
    // Steps and animations go in reading order. The animations that are in
    // view step together, as in PowerPoint, where frame k of a slide shows
    // frame k of each animation, or the last frame of a shorter one. An
    // animation inside a reveal plays once that reveal has appeared.
    // Forward, the deepest animations with frames left each take one step.
    // Back, the deepest ones that have moved step back, those furthest on
    // first, so a shorter animation waits on its last frame as it did.
    const ps = anims(s, step);
    const left = ps.filter(p => (d > 0 ? p.i < p.n - 1 : p.i > 0));
    if (left.length) {
      const deep = Math.max(...left.map(depth));
      let go = left.filter(p => depth(p) === deep);
      if (d < 0) { const top = Math.max(...go.map(p => p.i)); go = go.filter(p => p.i === top); }
      go.forEach(p => p.show(p.i + d));
      return;
    }
    const k = steps(slides[s]).length;
    if (d > 0) { if (step < k) { step++; render(true); return; } if (s < slides.length - 1) { s++; step = 0; enter(s, false); render(false); } }
    else { if (step > 0) { step--; render(false); return; } if (s > 0) { s--; step = steps(slides[s]).length; enter(s, true); render(false); } }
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
    else if (k === "Home") { s = 0; step = 0; enter(s, false); render(false); }
    else if (k === "End") { s = slides.length - 1; step = steps(slides[s]).length; enter(s, true); render(false); }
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
