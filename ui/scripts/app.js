(() => {
  "use strict";

  const tabsElement = document.getElementById("tabs");
  const address = document.getElementById("address");
  const form = document.getElementById("omnibox");
  const back = document.getElementById("back");
  const forward = document.getElementById("forward");
  const reload = document.getElementById("reload");
  const newTab = document.getElementById("newtab");
  const status = document.getElementById("status");

  function send(command) {
    const bridge = window.ipc;
    if (!bridge || typeof bridge.postMessage !== "function") {
      return;
    }
    bridge.postMessage(JSON.stringify(command));
  }

  function tabTitle(tab) {
    if (tab.title && tab.title.trim()) {
      return tab.title;
    }
    if (tab.url) {
      return tab.url;
    }
    return "New Tab";
  }

  function renderTabs(tabs, activeId) {
    const fragment = document.createDocumentFragment();

    for (const tab of tabs) {
      const element = document.createElement("div");
      element.className = "tab" + (tab.id === activeId ? " active" : "");
      element.setAttribute("role", "tab");
      element.setAttribute("aria-selected", tab.id === activeId ? "true" : "false");
      element.title = tabTitle(tab);

      const title = document.createElement("span");
      title.className = "tab-title";
      title.textContent = tabTitle(tab);

      const close = document.createElement("button");
      close.className = "tab-close";
      close.type = "button";
      close.setAttribute("aria-label", "Close tab");
      close.title = "Close tab";
      close.textContent = "\u00d7";
      close.addEventListener("click", (event) => {
        event.stopPropagation();
        send({ type: "closeTab", id: tab.id });
      });

      element.append(title, close);
      element.addEventListener("click", () => {
        send({ type: "activateTab", id: tab.id });
      });
      fragment.append(element);
    }

    tabsElement.replaceChildren(fragment);
  }

  function update(next) {
    document.body.classList.toggle("loading", Boolean(next.loading));
    back.disabled = !next.canGoBack;
    forward.disabled = !next.canGoForward;
    status.textContent = next.loading ? "Loading" : "";

    renderTabs(Array.isArray(next.tabs) ? next.tabs : [], next.activeId);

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
  newTab.addEventListener("click", () => send({ type: "newTab" }));
})();
