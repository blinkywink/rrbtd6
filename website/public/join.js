// rusttd6.com/join?<code>: opens RustTD6 straight into the room (rrbtd6://join/<code>), and shows
// the code to copy in case it doesn't open.
(function () {
  var code = (location.search.slice(1) || location.hash.slice(1)).replace(/[-\s]|%20/g, "").toUpperCase();
  var room = document.getElementById("room");
  var missing = document.getElementById("missing");
  if (!/^[2-9A-HJ-NP-Z]{8}$/.test(code)) {
    if (room) room.hidden = true;
    if (missing) missing.hidden = false;
    return;
  }
  var shown = code.slice(0, 4) + "-" + code.slice(4);
  var app = "rrbtd6://join/" + code;
  document.getElementById("code").textContent = shown;
  document.getElementById("open").href = app;
  var copy = document.getElementById("copy");
  copy.addEventListener("click", function () {
    var done = function () {
      copy.textContent = "Copied!";
      setTimeout(function () { copy.textContent = "Copy code"; }, 1500);
    };
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(shown).then(done, function () { copy.textContent = shown; });
    } else {
      copy.textContent = shown;
    }
  });
  location.replace(app);
})();
