(() => {
  "use strict";

  const address = document.getElementById("address");
  const form = document.getElementById("omnibox");
  const back = document.getElementById("back");
  const forward = document.getElementById("forward");
  const reload = document.getElementById("reload");
  const status = document.getElementById("status");

  function send(command) {
    const bridge = window.ipc;
    if (!bridge || typeof bridge.postMessage !== "function") {
      return;
    }
    bridge.postMessage(JSON.stringify(command));
  }

  function update(next) {
    document.body.classList.toggle("loading", Boolean(next.loading));
    back.disabled = !next.canGoBack;
    forward.disabled = !next.canGoForward;
    reload.disabled = false;
    status.textContent = next.loading ? "Loading" : "";

    if (document.activeElement !== address) {
      address.value = next.url || "";
    }
  }

  window.zolt = { update };

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const input = address.value.trim();
    if (!input) {
      return;
    }
    address.blur();
    send({ type: "navigate", input });
  });

  address.addEventListener("focus", () => address.select());

  address.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      address.blur();
    }
  });

  back.addEventListener("click", () => send({ type: "back" }));
  forward.addEventListener("click", () => send({ type: "forward" }));
  reload.addEventListener("click", () => send({ type: "reload" }));
})();
