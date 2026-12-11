// The Language (Rhai | Rust + Wasm) and API (1 | 2) selectors; Rust + Wasm needs API 2, so the two choices that
// would combine it with API 1 are disabled. Blocks tagged data-doc-lang / data-doc-api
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

  // Rust + Wasm scripts need API 2: the two never go together with API 1. Returns true if it moved the API.
  function enforce() {
    if (get("lang") !== "wasm" || get("api") !== "1") return false;
    root.dataset.docApi = "2"; save("api", "2");
    return true;
  }

  function sync(announce) {
    enforce();
    selects.forEach(function (s) {
      s.value = get(s.dataset.opt);
      // Rust + Wasm can't be picked under API 1, and API 1 can't be picked under Rust + Wasm.
      [].forEach.call(s.options, function (o) {
        o.disabled = (s.dataset.opt === "lang" && o.value === "wasm" && get("api") === "1") ||
                     (s.dataset.opt === "api" && o.value === "1" && get("lang") === "wasm");
      });
    });
    // The page's own "on this page" list drops sections the choice hides.
    [].forEach.call(document.querySelectorAll(".toc li"), function (li) {
      var a = li.querySelector("a"), t = a && document.getElementById(a.hash.slice(1));
      li.hidden = !!(t && hidden(t));
    });
    pager();
    links();
    if (announce) history.replaceState(null, "", url());
  }

  // Which pages are in the chosen variant: the sidebar list carries each page's tags.
  function inVariant(el) {
    return (!el.dataset.docLang || el.dataset.docLang === get("lang")) && (!el.dataset.docApi || el.dataset.docApi <= get("api"));
  }
  function pageIn(href) {
    var a = document.querySelector('.side a[href="' + href + '"]');
    return !a || inVariant(a.parentElement);
  }
  // Previous / next skip pages that are not in the variant.
  function pager() {
    var nav = document.querySelector(".pager");
    if (!nav) return;
    var list = [].filter.call(document.querySelectorAll(".side li"), inVariant).map(function (li) { return li.firstChild; });
    var i = list.findIndex(function (a) { return a.getAttribute("aria-current") === "page"; });
    if (i < 0) return;
    function link(a, cls, label) {
      return a ? '<a class="' + cls + '" href="' + a.getAttribute("href") + '"><span>' + label + "</span>" + a.innerHTML + "</a>" : "<span></span>";
    }
    nav.innerHTML = link(list[i - 1], "prev", "Previous") + link(list[i + 1], "next", "Next");
  }
  // A link in the text to a page outside the variant goes (an item or card) or becomes plain text.
  var linkPlan;
  function links() {
    var main = document.querySelector("main");
    if (!main) return;
    if (!linkPlan) {
      linkPlan = [].map.call(main.querySelectorAll('a[href^="/docs/"]'), function (a) {
        return { a: a, href: a.getAttribute("href"), page: a.getAttribute("href").split("#")[0].split("?")[0] };
      }).filter(function (l) { return !l.a.closest(".pager") && document.querySelector('.side a[href="' + l.page + '"]'); });
    }
    linkPlan.forEach(function (l) {
      var off = !pageIn(l.page), item = l.a.classList.contains("card") ? l.a : l.a.closest("li");
      if (item && (item === l.a || item.textContent.trim() === l.a.textContent.trim())) { item.hidden = off; return; }
      if (off) l.a.removeAttribute("href"); else l.a.setAttribute("href", l.href);
    });
  }

  function set(k, v, announce) {
    if (KEYS[k].indexOf(v) < 0) return;
    root.dataset[attr[k]] = v; save(k, v);
    sync(announce !== false);
  }

  var main = document.querySelector("main");
  function pageOk() {
    return !main || ((!main.dataset.pageLang || main.dataset.pageLang === get("lang")) && (!main.dataset.pageApi || main.dataset.pageApi <= get("api")));
  }
  selects.forEach(function (s) {
    s.addEventListener("change", function () {
      var k = s.dataset.opt;
      set(k, s.value);
      // This page is not in the new variant: go to its counterpart, or the start page.
      if (!pageOk()) location.href = ((k === "lang" && main.dataset.alt) || "/docs/") + "?lang=" + get("lang") + "&api=" + get("api");
    });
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
    if (lang && lang !== get("lang")) { set("lang", lang, false); changed.push(lang === "wasm" ? "Rust + Wasm (API 2)" : "Rhai"); }
    if (api && api > get("api")) { set("api", api, false); changed.push("API " + api); }    if (changed.length) {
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

  // Arriving (link, bookmark) at a page outside the choice: switch to a choice that includes it.
  if (!pageOk()) {
    var said = [];
    if (main.dataset.pageLang && main.dataset.pageLang !== get("lang")) { set("lang", main.dataset.pageLang, false); said.push(main.dataset.pageLang === "wasm" ? "Rust + Wasm (API 2)" : "Rhai"); }
    if (main.dataset.pageApi && main.dataset.pageApi > get("api")) { set("api", main.dataset.pageApi, false); said.push("API " + main.dataset.pageApi); }
    sync(true);
    toast("Switched to " + said.join(" and ") + ", where that page is.");
  }
  sync(false);
  reveal();
  // Keep the choice in the address, so a copied link opens the same view.
  if (/[?&](lang|api)=/.test(location.search)) history.replaceState(null, "", url());
})();
