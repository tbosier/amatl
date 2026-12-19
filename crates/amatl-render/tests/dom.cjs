// A small stand-in for a browser, enough to run the page script of a built
// page and see which frame, step and slide it shows. It parses the page,
// answers the selectors the script uses and records state. It does not lay
// anything out, so it says nothing about how a page looks.
//
// Usage: node dom.cjs page.html '[["key","ArrowRight"],["hash","#eq:a"],["log"]]'
// Each "log" prints one line: hash, the frame each animation shows, and
// which steps are shown. Actions before "start" run before the script.
// "motion" turns off reduced motion; ["progress", t] fixes where every
// animation is; "next" clicks the first Next button; ["paths", key] prints
// the paths of the mark with that key in the frame on show. ["seen", sel]
// prints 1 or 0 for each match: whether the stylesheet lets a reader see
// it. "print" switches to print rules; "intersect" tells every observer
// that its figures are in view; "playing" prints which animations play.
"use strict";
const fs = require("node:fs"), vm = require("node:vm");
const html = fs.readFileSync(process.argv[2], "utf8");
const actions = JSON.parse(process.argv[3] || '[["log"]]');

const VOID = new Set(["br", "img", "meta", "link", "input", "hr", "col", "source", "wbr"]);
class El {
  constructor(tag, attrs, parent) {
    this.localName = tag; this.attrs = attrs; this.parentNode = parent; this.children = [];
    this.listeners = {}; this.inert = false; this.disabled = false; this.text = "";
    const self = this;
    this.classList = {
      set: () => new Set((self.attrs.class || "").split(/\s+/).filter(Boolean)),
      contains: c => self.classList.set().has(c),
      add: c => { const s = self.classList.set(); s.add(c); self.attrs.class = [...s].join(" "); },
      remove: c => { const s = self.classList.set(); s.delete(c); self.attrs.class = [...s].join(" "); },
      toggle: (c, on) => { if (on === undefined) on = !self.classList.contains(c); on ? self.classList.add(c) : self.classList.remove(c); return on; },
    };
    this.style = { setProperty() {} };
    this.dataset = new Proxy({}, {
      get: (_, k) => typeof k === "string" ? self.attrs["data-" + k.replace(/[A-Z]/g, m => "-" + m.toLowerCase())] : undefined,
      set: (_, k, v) => { self.attrs["data-" + k.replace(/[A-Z]/g, m => "-" + m.toLowerCase())] = String(v); return true; },
    });
  }
  get id() { return this.attrs.id || ""; }
  get className() { return this.attrs.class || ""; }
  set className(v) { this.attrs.class = v; }
  get ownerSVGElement() { let p = this.parentNode; while (p && p.localName !== "svg") p = p.parentNode; return p || null; }
  getAttribute(n) { return n in this.attrs ? this.attrs[n] : null; }
  setAttribute(n, v) { this.attrs[n] = String(v); }
  get textContent() { return this.text + this.children.map(c => c.textContent).join(""); }
  set textContent(v) { this.text = String(v); this.children = []; }
  set innerHTML(v) { this.text = String(v); this.children = []; }
  get innerHTML() { return this.text; }
  addEventListener(k, f) { (this.listeners[k] ||= []).push(f); }
  dispatch(k, e) { for (let n = this; n; n = n.parentNode) { for (const f of n.listeners[k] || []) f(e); if (e.stopped) return; } }
  // An SVG is 100 pixels per unit of its viewBox; nothing else has a size.
  getBoundingClientRect() { return { left: 0, top: 0, width: this.localName === "svg" ? this.viewBox.baseVal.width * 100 : 0, height: 0 }; }
  get viewBox() { const v = (this.attrs.viewBox || "0 0 0 0").split(/[\s,]+/).map(Number); return { baseVal: { x: v[0], y: v[1], width: v[2], height: v[3] } }; }
  scrollIntoView() { log.scrolled = this.id; }
  focus() {}
  animate() { return { cancel() {}, playState: "running", effect: { getComputedTiming: () => ({ progress }) } }; }
  all() { const out = []; const go = e => { for (const c of e.children) { out.push(c); go(c); } }; go(this); return out; }
  matches(sel, scope) { return parse(sel).some(chain => match(this, chain, chain.length - 1, scope)); }
  querySelectorAll(sel) { return this.all().filter(e => e.matches(sel, this)); }
  querySelector(sel) { return this.querySelectorAll(sel)[0] || null; }
  closest(sel) { for (let n = this; n && n.localName; n = n.parentNode) if (n.matches(sel, null)) return n; return null; }
}

function parse(sel) {
  return sel.split(",").map(s => {
    const out = []; let comb = " ";
    for (const tok of s.trim().split(/\s+/)) {
      if (tok === ">") { comb = ">"; continue; }
      out.push({ comb, c: tok }); comb = " ";
    }
    return out;
  });
}
function one(e, c, scope) {
  if (c === ":scope") return e === scope;
  if (c === "*") return true;
  const m = c.match(/^([a-z0-9]*)((?:[.#][\w-]+|\[[^\]]+\]|:not\([^)]*\))*)$/i);
  if (!m) throw new Error("selector " + c);
  if (m[1] && m[1] !== e.localName) return false;
  for (const p of m[2].match(/[.#][\w-]+|\[[^\]]+\]|:not\([^)]*\)/g) || []) {
    if (p[0] === ".") { if (!e.classList.contains(p.slice(1))) return false; }
    else if (p[0] === "#") { if (e.id !== p.slice(1)) return false; }
    else if (p[0] === ":") { if (one(e, p.slice(5, -1), scope)) return false; }
    else { const [k, v] = p.slice(1, -1).split("="); if (!(k in e.attrs)) return false; if (v !== undefined && e.attrs[k] !== v.replace(/"/g, "")) return false; }
  }
  return true;
}
function match(e, chain, k, scope) {
  if (!e || !e.localName || !one(e, chain[k].c, scope)) return false;
  if (k === 0) return true;
  if (chain[k].comb === ">") return match(e.parentNode, chain, k - 1, scope);
  for (let p = e.parentNode; p && p.localName; p = p.parentNode) if (match(p, chain, k - 1, scope)) return true;
  return false;
}

// Parse the page.
const doc = new El("#document", {}, null);
let cur = doc, script = "", styles = "";
const re = /<!--[\s\S]*?-->|<(\/?)([a-zA-Z][\w:-]*)((?:\s+[^\s=>/]+(?:=(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*(\/?)>|([^<]+)/g;
let m;
while ((m = re.exec(html))) {
  if (m[5] !== undefined) { cur.text += m[5]; continue; }
  if (!m[2]) continue;
  const tag = m[2].toLowerCase();
  if (m[1]) { let p = cur; while (p && p.localName !== tag) p = p.parentNode; if (p) cur = p.parentNode; continue; }
  const attrs = {};
  for (const a of m[3].matchAll(/([^\s=]+)(?:=(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g)) attrs[a[1]] = (a[2] ?? a[3] ?? a[4] ?? "").replace(/&quot;/g, '"').replace(/&gt;/g, ">").replace(/&lt;/g, "<").replace(/&amp;/g, "&");
  if (tag === "script" || tag === "style") {
    const end = html.indexOf("</" + tag, re.lastIndex);
    if (tag === "script") script = html.slice(re.lastIndex, end);
    else styles += html.slice(re.lastIndex, end) + "\n";
    re.lastIndex = html.indexOf(">", end) + 1;
    continue;
  }
  const e = new El(tag, attrs, cur);
  cur.children.push(e);
  if (!m[4] && !VOID.has(tag)) cur = e;
}

const root = doc.querySelector("html") || doc;
const body = doc.querySelector("body") || root;
const log = {};
let progress = null, reduced = true;
const location = { hash: "" };
const winListeners = {};
const document = {
  documentElement: root, body, title: "",
  querySelector: s => doc.querySelector(s), querySelectorAll: s => doc.querySelectorAll(s),
  getElementById: id => doc.all().find(e => e.id === id) || null,
  addEventListener: (k, f) => doc.addEventListener(k, f),
};
const observers = [];
class IntersectionObserver { constructor(cb) { this.cb = cb; this.els = []; observers.push(this); } observe(e) { this.els.push(e); } }
const window = { addEventListener: (k, f) => (winListeners[k] ||= []).push(f), IntersectionObserver };
const history = { replaceState(_a, _b, h) { location.hash = h; } };
const ctx = {
  window, document, location, history, IntersectionObserver,
  matchMedia: () => ({ matches: reduced }), getComputedStyle: () => ({ opacity: "1", fill: "" }),
  setTimeout: () => 0, clearTimeout() {}, requestAnimationFrame: () => 0, cancelAnimationFrame() {},
};
const first = actions.findIndex(a => a[0] === "start");
const setup = a => {
  if (a[0] === "hash") location.hash = a[1];
  else if (a[0] === "motion") reduced = false;
  else if (a[0] === "progress") progress = a[1];
  else return false;
  return true;
};
for (const a of actions.slice(0, first < 0 ? 0 : first)) setup(a);
vm.runInNewContext(script, ctx);

// A small cascade for `display` and `visibility`, enough to say whether a
// reader can see an element. Rules inside @media apply only to the medium
// they name ("print"); rules with selectors this file cannot match are
// skipped.
let medium = "screen";
const rules = [];
{
  const css = styles.replace(/\/\*[\s\S]*?\*\//g, "");
  let k = 0, order = 0;
  const block = (text, media) => {
    let i = 0;
    while (i < text.length) {
      const open = text.indexOf("{", i);
      if (open < 0) break;
      const head = text.slice(i, open).trim();
      let depth = 1, j = open + 1;
      while (j < text.length && depth) { if (text[j] === "{") depth++; else if (text[j] === "}") depth--; j++; }
      const inner = text.slice(open + 1, j - 1);
      if (head.startsWith("@media")) block(inner, /^@media\s+print\b/.test(head) ? "print" : "other");
      else if (!head.startsWith("@")) {
        const decls = {};
        for (const d of inner.split(";")) {
          const m = d.match(/^\s*(display|visibility)\s*:\s*([^!]+?)\s*(!important)?\s*$/);
          if (m) decls[m[1]] = { v: m[2], imp: !!m[3] };
        }
        if (Object.keys(decls).length) for (const sel of head.split(",")) rules.push({ sel: sel.trim(), decls, media, order: order++ });
      }
      i = j;
    }
  };
  block(css, "screen");
  void k;
}
const spec = sel => {
  const ids = (sel.match(/#[\w-]+/g) || []).length, cls = (sel.match(/\.[\w-]+|\[[^\]]+\]|:(?!not\()[\w-]+/g) || []).length, tags = (sel.replace(/\([^)]*\)/g, "").match(/(^|[\s>])[a-z][\w-]*/gi) || []).length;
  return ids * 1e6 + cls * 1e3 + tags;
};
function computed(e, prop) {
  let best = null;
  for (const r of rules) {
    if (!r.decls[prop] || (r.media !== "screen" && r.media !== medium)) continue;
    let hit = false;
    try { hit = e.matches(r.sel, null); } catch (_) { continue; }
    if (!hit) continue;
    const w = [r.decls[prop].imp ? 1 : 0, spec(r.sel), r.order];
    if (!best || w[0] > best.w[0] || (w[0] === best.w[0] && (w[1] > best.w[1] || (w[1] === best.w[1] && w[2] > best.w[2])))) best = { w, v: r.decls[prop].v };
  }
  if (prop === "visibility" && (!best || best.v === "inherit")) return e.parentNode && e.parentNode.localName ? computed(e.parentNode, prop) : "visible";
  return best ? best.v : prop === "display" ? "block" : "visible";
}
const seen = e => { for (let n = e; n && n.localName; n = n.parentNode) if (computed(n, "display") === "none") return false; return computed(e, "visibility") === "visible"; };

const state = () => {
  const figs = doc.querySelectorAll("figure.anim").map(f => {
    const fr = f.querySelectorAll(":scope > .stage > .frame");
    const on = fr.findIndex(x => x.classList.contains("on"));
    return `${on + 1}/${fr.length}` + (fr.some((x, k) => x.inert !== (k !== on)) ? "!inert" : "");
  });
  const steps = doc.querySelectorAll(".step").map(s => (s.classList.contains("shown") ? "S" : "-")).join("");
  return [location.hash || "-", figs.join(" ") || "-", steps || "-"].join(" | ");
};
for (const a of actions.slice(first + 1)) {
  if (a[0] === "key") {
    const e = { key: a[1], target: body, preventDefault() {}, stopPropagation() { this.stopped = true; } };
    body.dispatch("keydown", e);
  } else if (a[0] === "hash") {
    location.hash = a[1];
    for (const f of winListeners.hashchange || []) f({});
  } else if (a[0] === "log") console.log(state());
  else if (a[0] === "next") doc.querySelector(".next").dispatch("click", {});
  else if (a[0] === "seen") console.log(doc.querySelectorAll(a[1]).map(e => (seen(e) ? "1" : "0")).join(""));
  else if (a[0] === "print") medium = "print";
  else if (a[0] === "intersect") for (const o of observers) o.cb(o.els.map(target => ({ isIntersecting: true, target })));
  else if (a[0] === "playing") console.log(doc.querySelectorAll("figure.anim").map(f => (f.querySelector(".play").getAttribute("aria-pressed") === "true" ? "playing" : "still")).join(" "));
  else if (a[0] === "paths") {
    const on = doc.querySelectorAll(".frame.on").pop();
    const g = on.all().find(e => e.attrs["data-key"] === a[1]);
    console.log(g ? (g.localName === "path" ? [g] : g.children).map(c => c.attrs.d).join(" ") : "none");
  } else setup(a);
}
