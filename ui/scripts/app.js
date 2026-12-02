(() => {
  "use strict";

  const tabsElement = document.getElementById("tabs");
  const address = document.getElementById("address");
  const form = document.getElementById("omnibox");
  const back = document.getElementById("back");
  const forward = document.getElementById("forward");
  const reload = document.getElementById("reload");
  const newTab = document.getElementById("newtab");
  const bookmark = document.getElementById("bookmark");
  const bookmarksButton = document.getElementById("bookmarks");
  const historyButton = document.getElementById("history");
  const status = document.getElementById("status");

  const panel = document.getElementById("panel");
  const panelTitle = document.getElementById("panel-title");
  const panelList = document.getElementById("panel-list");
  const panelClear = document.getElementById("panel-clear");
  const panelClose = document.getElementById("panel-close");

  let panelKind = null;
  let bookmarks = [];
  let historyEntries = [];

  function send(command) {
    const bridge = window.ipc;
    if (!bridge || typeof bridge.postMessage !== "function") {
      return;
    }
    bridge.postMessage(JSON.stringify(command));
  }

  window.addEventListener("error", (event) => {
    send({ type: "uiError", message: String(event.message || "unknown") });
  });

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
      element.className =
        "tab" +
        (tab.id === activeId ? " active" : "") +
        (tab.sleeping ? " sleeping" : "");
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

  function formatTime(seconds) {
    try {
      return new Date(seconds * 1000).toLocaleString();
    } catch {
      return "";
    }
  }

  function renderPanel() {
    if (!panelKind) {
      return;
    }

    const items = panelKind === "bookmarks" ? bookmarks : historyEntries;
    const fragment = document.createDocumentFragment();

    if (items.length === 0) {
      const empty = document.createElement("p");
      empty.className = "panel-empty";
      empty.textContent =
        panelKind === "bookmarks" ? "No bookmarks yet." : "No history yet.";
      fragment.append(empty);
    }

    for (const item of items) {
      const entry = document.createElement("button");
      entry.className = "entry";
      entry.type = "button";

      const title = document.createElement("span");
      title.className = "entry-title";
      title.textContent = item.title && item.title.trim() ? item.title : item.url;

      const url = document.createElement("span");
      url.className = "entry-url";
      url.textContent = item.url;

      entry.append(title, url);

      if (panelKind === "history") {
        const time = document.createElement("span");
        time.className = "entry-time";
        time.textContent = formatTime(item.visitedAt);
        entry.append(time);
      }

      entry.addEventListener("click", () => {
        panelKind = null;
        panel.hidden = true;
        send({ type: "openUrl", url: item.url });
      });
      fragment.append(entry);
    }

    panelList.replaceChildren(fragment);
  }

  function showPanel(kind) {
    if (panelKind === kind) {
      hidePanel();
      return;
    }

    panelKind = kind;
    panel.hidden = false;
    panelTitle.textContent = kind === "bookmarks" ? "Bookmarks" : "History";
    panelClear.hidden = kind !== "history";
    renderPanel();
    send({ type: "showPanel", kind });
  }

  function hidePanel() {
    if (!panelKind) {
      return;
    }
    panelKind = null;
    panel.hidden = true;
    send({ type: "closePanel" });
  }

  function update(next) {
    document.body.classList.toggle("loading", Boolean(next.loading));
    back.disabled = !next.canGoBack;
    forward.disabled = !next.canGoForward;
    const stats =
      (next.liveTabs || 0) +
      "/" +
      (Array.isArray(next.tabs) ? next.tabs.length : 0) +
      " live" +
      (next.memoryMb ? " \u00b7 " + next.memoryMb + " MB" : "");
    status.textContent = next.loading ? "Loading" : stats;

    bookmark.textContent = next.bookmarked ? "\u2605" : "\u2606";
    bookmark.setAttribute("aria-pressed", next.bookmarked ? "true" : "false");

    renderTabs(Array.isArray(next.tabs) ? next.tabs : [], next.activeId);

    if (document.activeElement !== address) {
      address.value = next.url || "";
    }

    panelKind = next.panel || null;
    panel.hidden = !panelKind;
    if (panelKind) {
      panelTitle.textContent = panelKind === "bookmarks" ? "Bookmarks" : "History";
      panelClear.hidden = panelKind !== "history";
      renderPanel();
    }
  }

  window.zolt = {
    update,
    bookmarks(list) {
      bookmarks = Array.isArray(list) ? list : [];
      renderPanel();
    },
    history(list) {
      historyEntries = Array.isArray(list) ? list : [];
      renderPanel();
    },
  };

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
  bookmark.addEventListener("click", () => send({ type: "toggleBookmark" }));
  bookmarksButton.addEventListener("click", () => showPanel("bookmarks"));
  historyButton.addEventListener("click", () => showPanel("history"));
  panelClose.addEventListener("click", hidePanel);
  panelClear.addEventListener("click", () => {
    historyEntries = [];
    renderPanel();
    send({ type: "clearHistory" });
  });

  send({ type: "uiReady" });
})();
