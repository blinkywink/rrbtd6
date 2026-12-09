// The Language (Rhai | Rust + Wasm) and API (1 | 2) selectors. Blocks tagged data-doc-lang / data-doc-api
// are hidden by CSS from the attributes the inline script in <head> sets on <html> before the first paint.
// This file wires the selectors, remembers the choice (localStorage and ?lang=&api=), and handles links to
// hidden content. Without JavaScript the selectors stay hidden and every page shows everything.
(function () {
  var root = document.documentElement;
  var KEYS = { lang: ["rhai", "wasm"], api: ["1", "2"] };
  var attr = { lang: "docLang", api: "docApi" };
  var selects = [].slice.call(document.querySelectorAll("select[data-opt]"));

  function get(k) { return root.dataset[attr[k]]; }
  function save(k, v) { try { localStorage.setItem("rusttd6-docs-" + k, v); } catch (e) {} }

  function url() {
    var q = new URLSearchParams(location.search);
    q.set("lang", get("lang")); q.set("api", get("api"));
    return location.pathname + "?" + q.toString() + location.hash;
  }
  function hidden(el) { return !el.getClientRects().length; }

  function sync(announce) {
    selects.forEach(function (s) { s.value = get(s.dataset.opt); });
    // Version card and language notice react to the choice.
    [].forEach.call(document.querySelectorAll(".version-card[data-needs]"), function (c) {
      var bad = c.dataset.needs === "2" && get("api") === "1";
      c.classList.toggle("bad", bad);
      var ok = c.querySelector(".version-ok"), warn = c.querySelector(".version-warn");
      if (ok) ok.hidden = bad;
      if (warn) warn.hidden = !bad;
    });
    var note = document.querySelector(".lang-note");
    if (note) note.hidden = get("lang") === note.querySelector("button").dataset.setLang;
    // The page's own "on this page" list drops sections the choice hides.
    [].forEach.call(document.querySelectorAll(".toc li"), function (li) {
      var a = li.querySelector("a"), t = a && document.getElementById(a.hash.slice(1));
      li.hidden = !!(t && hidden(t));
    });
    if (announce) history.replaceState(null, "", url());
  }

  function set(k, v, announce) {
    if (KEYS[k].indexOf(v) < 0) return;
    root.dataset[attr[k]] = v; save(k, v);
    sync(announce !== false);
  }

  selects.forEach(function (s) {
    s.addEventListener("change", function () { set(s.dataset.opt, s.value); });
  });
  [].forEach.call(document.querySelectorAll("[data-set-lang]"), function (b) {
    b.addEventListener("click", function () { set("lang", b.dataset.setLang); });
  });

  // A link (or the address) that points at hidden content switches the choice so the target shows.
  function reveal() {
    var id = decodeURIComponent(location.hash.slice(1)), t = id && document.getElementById(id);
    if (!t || !hidden(t)) return;
    var el = t, lang = null, api = null;
    for (; el && el !== document.body; el = el.parentElement) {
      if (el.dataset.docLang) lang = lang || el.dataset.docLang;
      if (el.dataset.docApi) api = api || el.dataset.docApi;
    }
    var changed = [];
    if (lang && lang !== get("lang")) { set("lang", lang, false); changed.push(lang === "wasm" ? "Rust + Wasm" : "Rhai"); }
    if (api && api > get("api")) { set("api", api, false); changed.push("API " + api); }
    if (changed.length) {
      sync(true);
      toast("Showing " + changed.join(" and ") + ", where that section is.");
      t.scrollIntoView();
    }
  }
  var timer;
  function toast(text) {
    var n = document.querySelector(".doc-toast");
    if (!n) {
      n = document.createElement("p"); n.className = "doc-toast"; n.setAttribute("role", "status");
      document.body.appendChild(n);
    }
    n.textContent = text; n.classList.add("on");
    clearTimeout(timer); timer = setTimeout(function () { n.classList.remove("on"); }, 5000);
  }
  addEventListener("hashchange", reveal);

  sync(false);
  reveal();
  // Keep the choice in the address, so a copied link opens the same view.
  if (/[?&](lang|api)=/.test(location.search)) history.replaceState(null, "", url());
})();
