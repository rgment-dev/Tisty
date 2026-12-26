var changed = function (change) {
  change.kind = "row";
  change.id = "recipe-rows/recipe";
  probe.call("ui.setItems", { items: [change] }).then(
    function () { document.getElementById("answer").textContent = "taken"; },
    function (why) { document.getElementById("answer").textContent = why; }
  );
};
document.getElementById("count").onclick = function () { changed({ count: 7 }); };
document.getElementById("away").onclick = function () { changed({ hidden: true }); };
probe.ready(function () { document.documentElement.dataset.ready = "yes"; });
