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
  const downloadsButton = document.getElementById("downloads");
  const findButton = document.getElementById("find");
  const muteButton = document.getElementById("mute");
  const settingsButton = document.getElementById("settings");
  const zoomIn = document.getElementById("zoomin");
  const zoomOut = document.getElementById("zoomout");
  const zoomReset = document.getElementById("zoomreset");
  const status = document.getElementById("status");

  const findbar = document.getElementById("findbar");
  const findInput = document.getElementById("find-input");
  const findStatus = document.getElementById("find-status");
  const findNext = document.getElementById("find-next");
  const findPrev = document.getElementById("find-prev");
  const findClose = document.getElementById("find-close");

  const panel = document.getElementById("panel");
  const panelTitle = document.getElementById("panel-title");
  const panelList = document.getElementById("panel-list");
  const panelClear = document.getElementById("panel-clear");
  const panelClose = document.getElementById("panel-close");

  let panelKind = null;
  let bookmarks = [];
  let historyEntries = [];
  let downloads = [];
  let settings = null;
  let activeTabId = null;

  const panelTitles = {
    bookmarks: "Bookmarks",
    history: "History",
    downloads: "Downloads",
    settings: "Settings",
  };

  const themeMedia = window.matchMedia("(prefers-color-scheme: dark)");

  function applyTheme(theme) {
    const resolved =
      theme === "dark" || (theme === "system" && themeMedia.matches)
        ? "dark"
        : "light";
    document.documentElement.dataset.theme = resolved;
  }

  themeMedia.addEventListener("change", () => applyTheme(settings?.theme));

  function settingRow(labelText, control) {
    const row = document.createElement("label");
    row.className = "setting";
    const label = document.createElement("span");
    label.textContent = labelText;
    row.append(label, control);
    return row;
  }

  function selectControl(id, value, options) {
    const select = document.createElement("select");
    select.id = id;
    for (const [optionValue, optionLabel] of options) {
      const option = document.createElement("option");
      option.value = optionValue;
      option.textContent = optionLabel;
      option.selected = optionValue === value;
      select.append(option);
    }
    return select;
  }

  function checkControl(id, checked) {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.id = id;
    input.checked = Boolean(checked);
    return input;
  }

  function numberControl(id, value, min, max) {
    const input = document.createElement("input");
    input.type = "number";
    input.id = id;
    input.min = String(min);
    input.max = String(max);
    input.value = String(value);
    return input;
  }

  function renderSettings() {
    const current = settings || {};
    const form = document.createElement("form");
    form.id = "settings-form";
    form.className = "settings";
    form.addEventListener("change", saveSettings);

    form.append(
      settingRow(
        "Search engine",
        selectControl("set-search", current.searchEngine, [
          ["duckDuckGo", "DuckDuckGo"],
          ["google", "Google"],
          ["bing", "Bing"],
          ["brave", "Brave"],
        ]),
      ),
      settingRow(
        "Theme",
        selectControl("set-theme", current.theme || "system", [
          ["system", "System"],
          ["light", "Light"],
          ["dark", "Dark"],
        ]),
      ),
      settingRow("Block trackers", checkControl("set-trackers", current.blockTrackers)),
      settingRow(
        "Strip tracking parameters",
        checkControl("set-strip", current.stripTrackingParams),
      ),
      settingRow("Send Do Not Track", checkControl("set-dnt", current.doNotTrack)),
      settingRow("Block autoplay", checkControl("set-autoplay", current.blockAutoplay)),
      settingRow(
        "Load user scripts from profile",
        checkControl("set-scripts", current.userScripts),
      ),
      settingRow("Restore session", checkControl("set-restore", current.restoreSession)),
      settingRow(
        "Live tab limit",
        numberControl("set-live", current.maxLiveTabs ?? 6, 2, 20),
      ),
      settingRow(
        "Sleep after (seconds)",
        numberControl("set-sleep", current.sleepAfterSeconds ?? 300, 0, 86400),
      ),
    );

    const note = document.createElement("p");
    note.className = "settings-note";
    note.textContent =
      "Tracker blocking and autoplay changes apply to newly opened pages. User scripts apply to new tabs.";
    form.append(note);

    panelList.replaceChildren(form);
  }

  function saveSettings() {
    const value = (id) => document.getElementById(id);
    const next = {
      searchEngine: value("set-search").value,
      theme: value("set-theme").value,
      blockTrackers: value("set-trackers").checked,
      stripTrackingParams: value("set-strip").checked,
      doNotTrack: value("set-dnt").checked,
      blockAutoplay: value("set-autoplay").checked,
      userScripts: value("set-scripts").checked,
      restoreSession: value("set-restore").checked,
      maxLiveTabs: Number(value("set-live").value),
      sleepAfterSeconds: Number(value("set-sleep").value),
    };
    settings = { ...currentSafe(), ...next };
    applyTheme(next.theme);
    send({ type: "updateSettings", settings: next });
  }

  function currentSafe() {
    return settings || {};
  }

  function panelItems(kind) {
    if (kind === "bookmarks") {
      return bookmarks;
    }
    if (kind === "history") {
      return historyEntries;
    }
    return downloads;
  }

  function hidePanel() {
    if (!panelKind) {
      return;
    }
    panelKind = null;
    panel.hidden = true;
    send({ type: "closePanel" });
  }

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

    if (panelKind === "settings") {
      renderSettings();
      return;
    }

    const items = panelItems(panelKind);
    const fragment = document.createDocumentFragment();

    if (items.length === 0) {
      const labels = {
        bookmarks: "No bookmarks yet.",
        history: "No history yet.",
        downloads: "No downloads yet.",
      };
      const empty = document.createElement("p");
      empty.className = "panel-empty";
      empty.textContent = labels[panelKind] || "Nothing here.";
      fragment.append(empty);
    }

    for (const item of items) {
      const isDownload = panelKind === "downloads";
      const entry = document.createElement(isDownload ? "div" : "button");
      entry.className = "entry" + (isDownload ? " static" : "");
      if (!isDownload) {
        entry.type = "button";
      }

      const title = document.createElement("span");
      title.className = "entry-title";
      if (isDownload) {
        const path = item.path || item.url;
        title.textContent = path.split("/").pop() || path;
      } else {
        title.textContent =
          item.title && item.title.trim() ? item.title : item.url;
      }

      const url = document.createElement("span");
      url.className = "entry-url";
      url.textContent = isDownload ? item.path || item.url : item.url;

      entry.append(title, url);

      if (isDownload) {
        const state = document.createElement("span");
        state.className = "entry-time";
        state.textContent = !item.done ? "Downloading" : item.ok ? "Saved" : "Failed";
        entry.append(state);
      } else if (panelKind === "history") {
        const time = document.createElement("span");
        time.className = "entry-time";
        time.textContent = formatTime(item.visitedAt);
        entry.append(time);
      }

      if (!isDownload) {
        entry.addEventListener("click", () => {
          panelKind = null;
          panel.hidden = true;
          send({ type: "openUrl", url: item.url });
        });
      }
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
    panelTitle.textContent = panelTitles[kind] || kind;
    panelClear.hidden = kind !== "history" && kind !== "downloads";
    panelClear.textContent = kind === "downloads" ? "Clear downloads" : "Clear history";
    renderPanel();
    send({ type: "showPanel", kind });
  }

  function openFind() {
    findbar.hidden = false;
    send({ type: "openFind" });
    findInput.focus();
    findInput.select();
  }

  function closeFind() {
    if (findbar.hidden) {
      return;
    }
    findbar.hidden = true;
    findStatus.textContent = "";
    send({ type: "closeFind" });
  }

  function runFind(forward, first) {
    const query = findInput.value;
    if (!query) {
      findStatus.textContent = "";
      return;
    }
    findStatus.textContent = "";
    send({ type: "find", query, forward, first: Boolean(first) });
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

    const tabs = Array.isArray(next.tabs) ? next.tabs : [];
    renderTabs(tabs, next.activeId);

    activeTabId = next.activeId;
    const active = tabs.find((tab) => tab.id === next.activeId);
    zoomReset.textContent = Math.round((active?.zoom ?? 1) * 100) + "%";
    applyTheme(next.theme || settings?.theme || "system");
    muteButton.setAttribute("aria-pressed", active?.muted ? "true" : "false");
    muteButton.textContent = active?.muted ? "\u2715" : "\u266b";
    muteButton.title = active?.muted ? "Unmute tab" : "Mute tab";

    if (document.activeElement !== address) {
      address.value = next.url || "";
    }

    panelKind = next.panel || null;
    panel.hidden = !panelKind;
    if (panelKind) {
      panelTitle.textContent = panelTitles[panelKind] || panelKind;
      panelClear.hidden = panelKind !== "history" && panelKind !== "downloads";
      panelClear.textContent =
        panelKind === "downloads" ? "Clear downloads" : "Clear history";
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
    downloads(list) {
      downloads = Array.isArray(list) ? list : [];
      renderPanel();
    },
    settings(value) {
      settings = value || {};
      applyTheme(settings.theme || "system");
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
  downloadsButton.addEventListener("click", () => showPanel("downloads"));
  settingsButton.addEventListener("click", () => showPanel("settings"));
  findButton.addEventListener("click", openFind);
  muteButton.addEventListener("click", () => send({ type: "toggleMute" }));
  zoomIn.addEventListener("click", () => send({ type: "zoomIn" }));
  zoomOut.addEventListener("click", () => send({ type: "zoomOut" }));
  zoomReset.addEventListener("click", () => send({ type: "zoomReset" }));
  panelClose.addEventListener("click", hidePanel);
  panelClear.addEventListener("click", () => {
    if (panelKind === "downloads") {
      downloads = [];
      renderPanel();
      send({ type: "clearDownloads" });
      return;
    }
    historyEntries = [];
    renderPanel();
    send({ type: "clearHistory" });
  });

  findClose.addEventListener("click", closeFind);
  findNext.addEventListener("click", () => runFind(true, false));
  findPrev.addEventListener("click", () => runFind(false, false));
  findInput.addEventListener("input", () => runFind(true, true));
  findInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      runFind(!event.shiftKey, false);
    }
    if (event.key === "Escape") {
      event.preventDefault();
      closeFind();
      address.focus();
    }
  });

  document.addEventListener("keydown", (event) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey) {
      return;
    }

    const key = event.key.toLowerCase();
    if (key === "escape") {
      closeFind();
      return;
    }

    if (event.shiftKey) {
      if (key === "b") {
        event.preventDefault();
        showPanel("bookmarks");
      } else if (key === "h") {
        event.preventDefault();
        showPanel("history");
      }
      return;
    }

    if (key === "t") {
      event.preventDefault();
      send({ type: "newTab" });
    } else if (key === "w") {
      event.preventDefault();
      if (activeTabId !== null) {
        send({ type: "closeTab", id: activeTabId });
      }
    } else if (key === "l") {
      event.preventDefault();
      address.focus();
      address.select();
    } else if (key === "r") {
      event.preventDefault();
      send({ type: "reload" });
    } else if (key === "f") {
      event.preventDefault();
      openFind();
    } else if (key === "j") {
      event.preventDefault();
      showPanel("downloads");
    } else if (key === "=" || key === "+") {
      event.preventDefault();
      send({ type: "zoomIn" });
    } else if (key === "-") {
      event.preventDefault();
      send({ type: "zoomOut" });
    } else if (key === "0") {
      event.preventDefault();
      send({ type: "zoomReset" });
    }
  });

  send({ type: "uiReady" });
})();
