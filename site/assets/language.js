/* Shows the page in another language. The words are in lang/<code>.json, the English text on the left.
   {0} and {1} there stand for numbers and names. A text without a translation stays English. */
"use strict";
const VB_LANGUAGE = (() => {
  const KNOWN = { en: "English", de: "Deutsch", es: "Español", fr: "Français", pt: "Português", ru: "Русский", "zh-CN": "简体中文" };
  const MARKS = [" · ", ". ", ", ", ": "];
  const ATTRIBUTES = ["title", "aria-label", "placeholder", "alt"];

  /* From { group: { english: translated } } to a function that translates one text. */
  function translator(groups) {
    const exact = new Map(), patterns = [], done = new Map();
    for (const group of Object.values(groups)) for (const [from, to] of Object.entries(group)) {
      if (from === to) continue;
      if (!/\{\d\}/.test(from)) {
        if (!exact.has(from.toLowerCase())) exact.set(from.toLowerCase(), to);
        exact.set(from, to);
        continue;
      }
      const order = [];
      const source = from.replace(/[.*+?^$()|[\]\\]/g, "\\$&").replace(/\{(\d)\}/g, (_, i) => { order.push(i); return "(.+?)"; });
      const letters = from.replace(/\{\d\}|[^a-z]/gi, "").length;
      patterns.push({ test: new RegExp("^" + source + "$"), order, to, letters, marked: MARKS.some((m) => from.includes(m)) });
    }
    patterns.sort((a, b) => b.letters - a.letters);

    function find(text, depth) {
      const whole = exact.get(text) ?? exact.get(text.toLowerCase());
      if (whole !== undefined) return whole;
      if (depth > 6 || !/[a-z]{2}|\bh\b/i.test(text)) return text;
      for (const p of patterns) {
        const hit = p.test.exec(text);
        if (!hit) continue;
        /* "{0} h ago" must not take in the part before a comma: "For NVIDIA, last review 2 h ago". */
        if (p.letters < 9 && !p.marked && hit.slice(1).some((v) => MARKS.some((m) => v.includes(m)))) continue;
        const values = {};
        let sure = p.letters >= 6;
        p.order.forEach((i, k) => {
          values[i] = find(hit[k + 1], depth + 1);
          sure ||= (hit[k + 1].length < 40 && /\d/.test(hit[k + 1])) || values[i] !== hit[k + 1];
        });
        /* "{0} to {1}" also fits ordinary sentences, such as what a mod says about itself. */
        /* A shortened month brings its own full stop: "27. Dez." */
        if (sure) return p.to.replace(/\{(\d)\}/g, (_, i) => values[i] ?? "").replace(/\.\.(?=\s|$)/g, ".");
      }
      const stop = exact.get(text + ".");
      if (stop !== undefined) return stop.replace(/[.。]$/, "");
      const mark = MARKS.find((m) => text.includes(m));
      return mark ? text.split(mark).map((part) => find(part, depth + 1)).join(mark) : text;
    }
    return (text) => {
      const plain = text.replace(/\s+/g, " ").trim();
      if (!plain) return text;
      if (!done.has(plain)) done.set(plain, find(plain, 0));
      const found = done.get(plain);
      return found === plain ? text : text.match(/^\s*/)[0] + found + text.match(/\s*$/)[0];
    };
  }

  function pick() {
    let saved = null;
    try { saved = localStorage.getItem("vb-language"); } catch { /* the browser's own language, then */ }
    if (KNOWN[saved]) return saved;
    for (const want of navigator.languages || []) {
      const hit = Object.keys(KNOWN).find((code) => code === want || code.split("-")[0] === want.split("-")[0]);
      if (hit) return hit;
    }
    return "en";
  }

  function watch(say) {
    const text = (node) => {
      if (node.parentElement?.closest("script, style, pre, code")) return;
      const to = say(node.data);
      if (to !== node.data) node.data = to;
    };
    const attributes = (node) => {
      for (const name of ATTRIBUTES) {
        const from = node.getAttribute(name);
        const to = from && say(from);
        if (to && to !== from) node.setAttribute(name, to);
      }
    };
    const all = (node) => {
      if (node.nodeType === Node.TEXT_NODE) return text(node);
      if (node.nodeType !== Node.ELEMENT_NODE) return;
      const walk = document.createTreeWalker(node, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
      for (let at = node; at; at = walk.nextNode()) at.nodeType === Node.TEXT_NODE ? text(at) : attributes(at);
    };
    new MutationObserver((changes) => {
      for (const c of changes) {
        if (c.type === "childList") c.addedNodes.forEach(all);
        else c.type === "attributes" ? attributes(c.target) : text(c.target);
      }
    }).observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRIBUTES });
    all(document.documentElement);
  }

  if (typeof document === "undefined") return { translator };
  const code = pick();
  if (code !== "en") {
    document.documentElement.lang = code;
    fetch("lang/" + code + ".json").then((res) => {
      if (!res.ok) throw new Error("HTTP " + res.status);
      return res.json();
    }).then((groups) => watch(translator(groups))).catch((error) => console.warn("Language:", error.message));
  }
  document.addEventListener("DOMContentLoaded", () => {
    const box = document.createElement("select");
    box.setAttribute("aria-label", "Language");
    for (const key in KNOWN) box.append(new Option(KNOWN[key], key));
    box.value = code;
    box.onchange = () => {
      try { localStorage.setItem("vb-language", box.value); } catch { return; }
      location.reload();
    };
    document.querySelector("footer .wrap")?.append(box);
  });
  /* For dates and numbers: undefined keeps the reader's own way of writing them. */
  return { code: code === "en" ? undefined : code };
})();
if (typeof module !== "undefined") module.exports = VB_LANGUAGE;
