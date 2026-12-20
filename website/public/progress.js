// The Progress pages' sort buttons (website/build_progress.py): each list of rows (ul.sortable) gets a
// row of buttons that reorders it by name, by share matching or by runs recorded. Rows carry their
// counts in data-done / data-total. Without this script the rows keep the page's order.
(function () {
  var keys = [
    ["Page order", null],
    ["Name", function (a, b) { return a.name.localeCompare(b.name); }],
    ["Most matching", function (a, b) { return b.share - a.share || b.total - a.total; }],
    ["Least matching", function (a, b) { return a.share - b.share || b.total - a.total; }],
    ["Most runs", function (a, b) { return b.total - a.total; }]
  ];
  document.querySelectorAll("ul.sortable").forEach(function (list, n) {
    var rows = Array.prototype.map.call(list.children, function (li, i) {
      var done = Number(li.dataset.done) || 0, total = Number(li.dataset.total) || 0;
      var name = li.querySelector(".pname");
      return { li: li, i: i, name: name ? name.textContent : "", total: total, share: total ? done / total : -1 };
    });
    var bar = document.createElement("div");
    bar.className = "psort";
    bar.setAttribute("role", "group");
    bar.setAttribute("aria-label", "Sort these rows");
    keys.forEach(function (key, k) {
      var b = document.createElement("button");
      b.type = "button";
      b.textContent = key[0];
      b.setAttribute("aria-pressed", k === 0 ? "true" : "false");
      b.addEventListener("click", function () {
        var order = rows.slice().sort(key[1] || function (a, c) { return a.i - c.i; });
        order.forEach(function (r) { list.appendChild(r.li); });
        bar.querySelectorAll("button").forEach(function (o) { o.setAttribute("aria-pressed", o === b ? "true" : "false"); });
      });
      bar.appendChild(b);
    });
    list.parentNode.insertBefore(bar, list);
  });
})();
