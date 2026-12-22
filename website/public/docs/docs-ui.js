// Search and Copy buttons for the docs. Without JavaScript the search box stays hidden and code is
// selected by hand; everything else works the same.
(function () {
  // Neither the search box nor the selectors send anything anywhere: Enter in them stays on the page.
  // (A listener here, not onsubmit="...": the site's security policy blocks inline handlers.)
  [].forEach.call(document.querySelectorAll("form.doc-search, form.doc-opts"), function (form) {
    form.addEventListener("submit", function (ev) { ev.preventDefault(); });
  });

  // ---- Copy buttons: one per code block, in the block's wrapper (so it stays put when the code scrolls).
  [].forEach.call(document.querySelectorAll(".code-wrap"), function (wrap) {
    var pre = wrap.querySelector("pre");
    if (!pre || !navigator.clipboard) return;
    var b = document.createElement("button");
    b.type = "button"; b.className = "copy"; b.textContent = "Copy";
    b.setAttribute("aria-label", "Copy this code");
    b.addEventListener("click", function () {
      navigator.clipboard.writeText(pre.textContent).then(function () {
        b.textContent = "Copied"; b.classList.add("done");
        setTimeout(function () { b.textContent = "Copy"; b.classList.remove("done"); }, 1600);
      }, function () { b.textContent = "Press Ctrl+C"; });
    });
    wrap.appendChild(b);
    wrap.classList.add("has-copy");
  });

  // ---- Search: /docs/search-index.json (written by build_docs.py), fetched the first time a box is used.
  var forms = [].slice.call(document.querySelectorAll(".doc-search"));
  if (!forms.length) return;
  var index = null, loading = null;
  function load() {
    // A failed fetch (offline for a moment, an error page) isn't kept: the next keystroke tries again.
    if (!loading) loading = fetch("/docs/search-index.json").then(function (r) {
      if (!r.ok) throw new Error("search index: " + r.status);
      return r.json();
    }).then(function (rows) {
      index = rows.map(function (r) { return { url: r[0], page: r[1], head: r[2], text: r[3], lp: r[1].toLowerCase(), lh: r[2].toLowerCase(), lt: r[3].toLowerCase() }; });
    }, function (e) { loading = null; throw e; });
    return loading;
  }
  function esc(s) { return s.replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function find(q) {
    var terms = q.toLowerCase().split(/\s+/).filter(Boolean), out = [];
    if (!terms.length) return out;
    index.forEach(function (e) {
      var score = 0;
      for (var i = 0; i < terms.length; i++) {
        var t = terms[i], s = 0;
        if (e.lh.indexOf(t) >= 0) s += e.lh === t ? 40 : 20;
        if (e.lp.indexOf(t) >= 0) s += e.head ? 6 : 24;
        var at = e.lt.indexOf(t);
        if (at >= 0) s += 4 + (at < 200 ? 2 : 0);
        if (!s) return;
        score += s;
      }
      out.push({ e: e, score: score, term: terms[0] });
    });
    out.sort(function (a, b) { return b.score - a.score; });
    return out.slice(0, 10);
  }
  function snippet(e, term) {
    var at = e.lt.indexOf(term), from = Math.max(0, at - 40);
    if (at < 0) from = 0;
    var s = e.text.slice(from, from + 110);
    return (from ? "…" : "") + s + (from + 110 < e.text.length ? "…" : "");
  }
  forms.forEach(function (form) {
    var input = form.querySelector("input"), list = form.querySelector("ul"), picked = -1;
    function close() { list.hidden = true; picked = -1; }
    function mark() {
      [].forEach.call(list.children, function (li, i) { li.classList.toggle("on", i === picked); });
      if (list.children[picked]) list.children[picked].scrollIntoView({ block: "nearest" });
    }
    function show() {
      var q = input.value.trim();
      if (!q) return close();
      load().then(function () {
        if (input.value.trim() !== q) return;
        var hits = find(q);
        list.innerHTML = hits.length ? hits.map(function (h) {
          return '<li><a href="' + esc(h.e.url) + '"><strong>' + esc(h.e.head || h.e.page) + "</strong>" +
            (h.e.head ? "<em>" + esc(h.e.page) + "</em>" : "") + "<span>" + esc(snippet(h.e, h.term)) + "</span></a></li>";
        }).join("") : '<li class="none">Nothing found</li>';
        list.hidden = false; picked = -1;
      }, function () { list.innerHTML = '<li class="none">Search could not load</li>'; list.hidden = false; });
    }
    input.addEventListener("focus", function () { load().catch(function () {}); if (input.value.trim()) show(); });
    input.addEventListener("input", show);
    input.addEventListener("keydown", function (ev) {
      var n = list.querySelectorAll("a").length;
      if (ev.key === "Escape") { close(); input.blur(); }
      else if (ev.key === "ArrowDown" && n) { picked = (picked + 1) % n; mark(); ev.preventDefault(); }
      else if (ev.key === "ArrowUp" && n) { picked = (picked - 1 + n) % n; mark(); ev.preventDefault(); }
      else if (ev.key === "Enter" && n) { var a = list.querySelectorAll("a")[Math.max(picked, 0)]; if (a) location.href = a.href; }
    });
    document.addEventListener("click", function (ev) { if (!form.contains(ev.target)) close(); });
  });
  // "/" puts the cursor in the search box that is showing.
  document.addEventListener("keydown", function (ev) {
    if (ev.key !== "/" || ev.ctrlKey || ev.metaKey || ev.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName)) return;
    for (var i = 0; i < forms.length; i++) {
      var input = forms[i].querySelector("input");
      if (input.getClientRects().length) { input.focus(); ev.preventDefault(); return; }
    }
  });
})();
