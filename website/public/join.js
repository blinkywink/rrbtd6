// rusttd6.com/join?<code>: opens RustTD6 straight into the room (rrbtd6://join/<code>).
(function () {
  var code = (location.search.slice(1) || location.hash.slice(1)).replace(/[-\s]|%20/g, "").toUpperCase();
  if (!/^[2-9A-HJ-NP-Z]{8}$/.test(code)) return;
  var app = "rrbtd6://join/" + code;
  var open = document.getElementById("open");
  if (open) {
    open.href = app;
    open.textContent = code.slice(0, 4) + "-" + code.slice(4);
  }
  location.replace(app);
})();
