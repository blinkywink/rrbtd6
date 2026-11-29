// Room links (rusttd6.com/join/<code>): GitHub Pages serves the 404 page for them, and this turns
// it into the join page and opens RustTD6 (rrbtd6://join/<code>), which joins the room.
(function () {
  var match = location.pathname.match(/^\/join\/([A-Za-z0-9-]{1,40})\/?$/);
  if (!match) return;
  var code = match[1].replace(/-/g, "").toUpperCase();
  if (!/^[23456789ABCDEFGHJKLMNPQRSTUVWXYZ]{8}$/.test(code)) return;
  var shown = code.slice(0, 4) + "-" + code.slice(4);
  var app = "rrbtd6://join/" + code;
  var hero = document.querySelector(".hero.lost");
  if (!hero) return;
  document.title = "Join " + shown + " | RustTD6";
  var add = function (tag, className, text) {
    var el = document.createElement(tag);
    if (className) el.className = className;
    if (text) el.textContent = text;
    hero.appendChild(el);
    return el;
  };
  hero.textContent = "";
  add("h1", "", "Join a co-op room");
  var shownCode = add("p", "lede", shown);
  shownCode.style.fontSize = "2.25rem";
  shownCode.style.letterSpacing = "0.1em";
  shownCode.style.fontWeight = "700";
  var cta = add("div", "cta");
  var open = document.createElement("a");
  open.className = "download";
  open.href = app;
  open.textContent = "Open RustTD6";
  cta.appendChild(open);
  add("p", "lede", "If RustTD6 doesn't open, start it and go to Co-op, then Join Match, and enter the code above.");
  var fine = add("p", "fine", "Don't have RustTD6? ");
  var download = document.createElement("a");
  download.href = "https://github.com/blinkywink/rrbtd6/releases/latest/download/RustTD6Setup.exe";
  download.textContent = "Download it";
  fine.appendChild(download);
  location.href = app;
})();
