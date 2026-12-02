(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);

  const tabsEl = $("tabs");
  const address = $("address");
  const omnibox = $("omnibox");
  const back = $("back");
  const forward = $("forward");
  const reload = $("reload");
  const newTab = $("newtab");
  const menuButton = $("menu");
  const bookmark = $("bookmark");
  const findButton = $("find");
  const downloadsButton = $("downloads");
  const settingsButton = $("settings");
  const security = $("security");

  const findbar = $("findbar");
  const findInput = $("find-input");
  const findStatus = $("find-status");
  const findPrev = $("find-prev");
  const findNext = $("find-next");
  const findClose = $("find-close");

  const panel = $("panel");
  const panelTitle = $("panel-title");
  const panelBody = $("panel-body");
  const panelClear = $("panel-clear");
  const panelClose = $("panel-close");
  const panelBack = $("panel-back");
  const toast = $("toast");

  const icons = {
    close: '<svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8"/></svg>',
    pin: '<svg viewBox="0 0 16 16"><path d="M9.5 2.5 13.5 6.5M11 5 7 9l-3 .6L3.4 13l3.4-3.6L7 9l4-4"/></svg>',
    mute: '<svg viewBox="0 0 16 16"><path d="M3 6.5h2.5L9 4v8L5.5 9.5H3zM11 6l3 4M14 6l-3 4"/></svg>',
    private: '<svg viewBox="0 0 16 16"><path d="M2.5 8s2-3.5 5.5-3.5S13.5 8 13.5 8 11.5 11.5 8 11.5 2.5 8 2.5 8z"/><circle cx="8" cy="8" r="1.5"/><path d="m2 2 12 12"/></svg>',
    newTab: '<svg viewBox="0 0 16 16"><path d="M8 3.5v9M3.5 8h9"/></svg>',
    privateTab: '<svg viewBox="0 0 16 16"><path d="M2.5 8s2-3.5 5.5-3.5S13.5 8 13.5 8 11.5 11.5 8 11.5 2.5 8 2.5 8z"/><circle cx="8" cy="8" r="1.5"/></svg>',
    reopen: '<svg viewBox="0 0 16 16"><path d="M3 8a5 5 0 1 0 1.4-3.5M3 2.8v2.7h2.7"/></svg>',
    duplicate: '<svg viewBox="0 0 16 16"><rect x="5.5" y="5.5" width="8" height="8" rx="1.3"/><path d="M10.5 3.5h-8v8"/></svg>',
    bookmarks: '<svg viewBox="0 0 16 16"><path d="m8 2.4 1.7 3.5 3.9.6-2.8 2.7.7 3.9L8 11.3l-3.5 1.8.7-3.9-2.8-2.7 3.9-.6L8 2.4z"/></svg>',
    history: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="5.5"/><path d="M8 4.8V8l2.3 1.4"/></svg>',
    downloads: '<svg viewBox="0 0 16 16"><path d="M8 2.5v7M5 7l3 3 3-3M3 13h10"/></svg>',
    find: '<svg viewBox="0 0 16 16"><circle cx="7" cy="7" r="4.2"/><path d="m10.2 10.2 3 3"/></svg>',
    reader: '<svg viewBox="0 0 16 16"><path d="M2.5 3.5h11v9h-11zM5 6h6M5 8.5h6M5 11h4"/></svg>',
    print: '<svg viewBox="0 0 16 16"><path d="M4.5 6V2.8h7V6M4.5 11.5H3V6.5h10v5h-1.5M4.5 9.5h7v3.7h-7z"/></svg>',
    devtools: '<svg viewBox="0 0 16 16"><path d="m5.5 5.5-3 2.5 3 2.5M10.5 5.5l3 2.5-3 2.5M9 3.5l-2 9"/></svg>',
    fullscreen: '<svg viewBox="0 0 16 16"><path d="M3 6V3h3M13 6V3h-3M3 10v3h3M13 10v3h-3"/></svg>',
    settings: '<svg viewBox="0 0 16 16"><circle cx="8" cy="8" r="2.1"/><path d="M8 1.8v1.6M8 12.6v1.6M1.8 8h1.6M12.6 8h1.6M3.6 3.6l1.1 1.1M11.3 11.3l1.1 1.1M3.6 12.4l1.1-1.1M11.3 4.7l1.1-1.1"/></svg>',
    closeTab: '<svg viewBox="0 0 16 16"><path d="m4 4 8 8M12 4l-8 8"/></svg>',
  };

  const strings = {
    en: {
      newTab: "New tab",
      newPrivate: "New private tab",
      reopen: "Reopen closed tab",
      duplicate: "Duplicate tab",
      pin: "Pin tab",
      unpin: "Unpin tab",
      closeTab: "Close tab",
      bookmarks: "Bookmarks",
      history: "History",
      downloads: "Downloads",
      find: "Find in page",
      zoomIn: "Zoom in",
      zoomOut: "Zoom out",
      zoomReset: "Reset zoom",
      reader: "Reader view",
      print: "Print",
      devtools: "Developer tools",
      fullscreen: "Full screen",
      settings: "Settings",
      menu: "Menu",
      searchMenu: "Search tabs, history, bookmarks and actions",
      actions: "Actions",
      openTabs: "Open tabs",
      search: "Search or enter address",
      findPlaceholder: "Find in page",
      addressLabel: "Address and search",
      back: "Back",
      forward: "Forward",
      reload: "Reload",
      bookmarkTitle: "Bookmark this page",
      tabLabel: "Tabs",
      pageTools: "Page tools",
      clearHistory: "Clear history",
      clearDownloads: "Clear downloads",
      remove: "Remove",
      emptyBookmarks: "No bookmarks yet.",
      emptyHistory: "No history yet.",
      emptyDownloads: "No downloads yet.",
      noResults: "Nothing matches.",
      downloading: "Downloading",
      saved: "Saved",
      failed: "Failed",
      bookmarkAdded: "Bookmark added",
      bookmarkRemoved: "Bookmark removed",
      appearance: "Appearance",
      privacy: "Privacy",
      performance: "Performance",
      language: "Language",
      theme: "Theme",
      system: "System",
      light: "Light",
      dark: "Dark",
      engineLanguage: "Interface language",
      auto: "Automatic",
      english: "English",
      russian: "Russian",
      searchEngine: "Search engine",
      restoreSession: "Restore tabs on startup",
      blockTrackers: "Block tracker sites",
      stripParams: "Strip tracking parameters",
      dnt: "Send Do Not Track",
      autoplay: "Block autoplay",
      userScripts: "Load user scripts",
      liveTabs: "Live tab limit",
      sleepAfter: "Sleep background tabs after (seconds)",
      newTabFallback: "New tab",
      privateFallback: "Private tab",
      close: "Close",
      backToPage: "Back to page",
      settingsNote: "Tracker and autoplay changes apply to newly opened pages. User scripts apply to new tabs.",
      httpsOnly: "Upgrade addresses to HTTPS",
      importBookmarks: "Import bookmarks",
      imported: (n) => `Imported ${n} bookmarks`,
      importNone: "No Chrome, Edge or Brave bookmarks found",
      site: "Site information",
      split: "Split view",
      splitNeedsTab: "Open another tab to use split view",
      connection: "Connection",
      secure: "Secure HTTPS",
      insecure: "Not secure",
      engine: "Rendering engine",
      memory: "Memory",
      liveTabsLabel: "Live tabs",
      blocked: "Blocked",
      open: "Open",
      showFolder: "Show folder",
      unlockCopy: "Unlock copy and right-click",
      clearSiteData: "Clear cookies and storage",
      copyUnlocked: "Copy restrictions removed",
      dataCleared: "Cookies and storage cleared",

      tabCount: (n) => `${n} tabs`,
    },
    ru: {
      newTab: "Новая вкладка",
      newPrivate: "Новая приватная вкладка",
      reopen: "Вернуть закрытую вкладку",
      duplicate: "Дублировать вкладку",
      pin: "Закрепить вкладку",
      unpin: "Открепить вкладку",
      closeTab: "Закрыть вкладку",
      bookmarks: "Закладки",
      history: "История",
      downloads: "Загрузки",
      find: "Поиск на странице",
      zoomIn: "Увеличить",
      zoomOut: "Уменьшить",
      zoomReset: "Сбросить масштаб",
      reader: "Режим чтения",
      print: "Печать",
      devtools: "Инструменты разработчика",
      fullscreen: "Полный экран",
      settings: "Настройки",
      menu: "Меню",
      searchMenu: "Поиск по вкладкам, истории, закладкам и действиям",
      actions: "Действия",
      openTabs: "Открытые вкладки",
      search: "Поиск или адрес",
      findPlaceholder: "Найти на странице",
      addressLabel: "Адрес и поиск",
      back: "Назад",
      forward: "Вперёд",
      reload: "Обновить",
      bookmarkTitle: "Добавить в закладки",
      tabLabel: "Вкладки",
      pageTools: "Инструменты страницы",
      clearHistory: "Очистить историю",
      clearDownloads: "Очистить загрузки",
      remove: "Удалить",
      emptyBookmarks: "Закладок пока нет.",
      emptyHistory: "История пуста.",
      emptyDownloads: "Загрузок пока нет.",
      noResults: "Ничего не найдено.",
      downloading: "Загружается",
      saved: "Сохранено",
      failed: "Ошибка",
      bookmarkAdded: "Добавлено в закладки",
      bookmarkRemoved: "Удалено из закладок",
      appearance: "Оформление",
      privacy: "Приватность",
      performance: "Производительность",
      language: "Язык",
      theme: "Тема",
      system: "Системная",
      light: "Светлая",
      dark: "Тёмная",
      engineLanguage: "Язык интерфейса",
      auto: "Автоматически",
      english: "Английский",
      russian: "Русский",
      searchEngine: "Поисковая система",
      restoreSession: "Восстанавливать вкладки при запуске",
      blockTrackers: "Блокировать трекеры",
      stripParams: "Убирать трекинг-параметры",
      dnt: "Отправлять Do Not Track",
      autoplay: "Блокировать автозапуск",
      userScripts: "Загружать пользовательские скрипты",
      liveTabs: "Лимит живых вкладок",
      sleepAfter: "Усыплять фоновые вкладки через (секунд)",
      newTabFallback: "Новая вкладка",
      privateFallback: "Приватная вкладка",
      close: "Закрыть",
      backToPage: "Вернуться к странице",
      settingsNote: "Блокировка трекеров и автозапуск применяются к новым страницам. Скрипты — к новым вкладкам.",
      httpsOnly: "Открывать адреса через HTTPS",
      importBookmarks: "Импорт закладок",
      imported: (n) => `Импортировано закладок: ${n}`,
      importNone: "Закладки Chrome, Edge или Brave не найдены",
      site: "Информация о сайте",
      split: "Разделённый экран",
      splitNeedsTab: "Откройте вторую вкладку для разделённого экрана",
      connection: "Соединение",
      secure: "Защищённый HTTPS",
      insecure: "Не защищено",
      engine: "Движок",
      memory: "Память",
      liveTabsLabel: "Живых вкладок",
      blocked: "Заблокировано",
      open: "Открыть",
      showFolder: "Показать папку",
      unlockCopy: "Разрешить копирование и правый клик",
      clearSiteData: "Очистить cookie и хранилище",
      copyUnlocked: "Ограничения копирования сняты",
      dataCleared: "Cookie и хранилище очищены",

      tabCount: (n) => `${n} вкладок`,
    },
  };

  let state = {};
  let panelKind = null;
  let settings = null;
  let bookmarks = [];
  let historyEntries = [];
  let downloads = [];
  let suggestions = [];
  let siteInfo = null;
  let language = "en";
  let locale = "en";
  let lastOrder = "";
  let findVisible = false;
  let toastTimer = 0;
  const tabNodes = new Map();

  function t(key, ...args) {
    const value = (strings[locale] && strings[locale][key]) || strings.en[key] || key;
    return typeof value === "function" ? value(...args) : value;
  }

  function send(command) {
    const bridge = window.ipc;
    if (!bridge || typeof bridge.postMessage !== "function") {
      return;
    }
    bridge.postMessage(JSON.stringify(command));
  }

  function resolveLocale(value) {
    if (value === "ru" || value === "en") {
      return value;
    }
    return String(navigator.language || "en").toLowerCase().startsWith("ru") ? "ru" : "en";
  }

  function applyLocale(value) {
    language = value || "auto";
    locale = resolveLocale(language);
    document.documentElement.lang = locale;
    address.placeholder = t("search");
    address.setAttribute("aria-label", t("addressLabel"));
    findInput.placeholder = t("findPlaceholder");
    newTab.title = t("newTab");
    newTab.setAttribute("aria-label", t("newTab"));
    back.title = `${t("back")} (Alt+Left)`;
    forward.title = `${t("forward")} (Alt+Right)`;
    reload.title = `${t("reload")} (Ctrl+R)`;
    bookmark.title = t("bookmarkTitle");
    menuButton.title = t("menu");
    findButton.title = t("find");
    downloadsButton.title = t("downloads");
    settingsButton.title = t("settings");
    panelBack.title = t("backToPage");
    panelClose.title = t("close");
    findClose.title = t("close");
    document.querySelector(".tabs").setAttribute("aria-label", t("tabLabel"));
    document.querySelector(".tools").setAttribute("aria-label", t("pageTools"));
    if (panelKind) {
      renderPanel();
    }
    renderTabs(state.tabs || [], state.activeId);
  }

  function applyTheme(theme) {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const resolved = theme === "dark" || (theme === "system" && media.matches) ? "dark" : "light";
    document.documentElement.dataset.theme = resolved;
  }

  function showToast(message) {
    toast.textContent = message;
    toast.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast.hidden = true;
    }, 2200);
  }

  /* ---------- tabs ---------- */

  function tabFallback(tab) {
    if (tab.private) {
      return t("privateFallback");
    }
    return tab.url || t("newTabFallback");
  }

  function tabIcon(tab) {
    if (tab.loading) {
      return '<span class="tab-spinner"></span>';
    }
    if (tab.private) {
      return icons.private;
    }
    if (tab.pinned) {
      return icons.pin;
    }
    if (tab.muted) {
      return icons.mute;
    }
    return '<span class="tab-dot"></span>';
  }

  function buildTab(tab) {
    const element = document.createElement("div");
    element.className = "tab";
    element.setAttribute("role", "tab");
    element.dataset.id = String(tab.id);

    const icon = document.createElement("span");
    icon.className = "tab-icon";
    const title = document.createElement("span");
    title.className = "tab-title";
    const close = document.createElement("button");
    close.className = "tab-close";
    close.type = "button";
    close.innerHTML = icons.close;
    close.addEventListener("click", (event) => {
      event.stopPropagation();
      send({ type: "closeTab", id: tab.id });
    });

    element.append(icon, title, close);
    element.draggable = true;
    element.addEventListener("dragstart", (event) => {
      event.dataTransfer.setData("text/plain", String(tab.id));
      event.dataTransfer.effectAllowed = "move";
      element.classList.add("dragging");
    });
    element.addEventListener("dragend", () => element.classList.remove("dragging"));
    element.addEventListener("dragover", (event) => {
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
    });
    element.addEventListener("drop", (event) => {
      event.preventDefault();
      const dragged = Number(event.dataTransfer.getData("text/plain"));
      const index = (state.tabs || []).findIndex((item) => item.id === tab.id);
      if (dragged && dragged !== tab.id && index >= 0) {
        send({ type: "moveTab", id: dragged, index });
      }
    });
    element.addEventListener("click", () => send({ type: "activateTab", id: tab.id }));
    element.addEventListener("auxclick", (event) => {
      if (event.button === 1) {
        event.preventDefault();
        send({ type: "closeTab", id: tab.id });
      }
    });
    element.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      send({ type: "activateTab", id: tab.id });
      showPanel("menu");
    });
    return element;
  }

  function updateTab(element, tab, activeId) {
    const title = (tab.title && tab.title.trim()) || tabFallback(tab);
    const classes =
      "tab" +
      (tab.id === activeId ? " active" : "") +
      (tab.sleeping ? " sleeping" : "") +
      (tab.private ? " private" : "") +
      (tab.split ? " split" : "");
    if (element.className !== classes) {
      element.className = classes;
    }
    element.setAttribute("aria-selected", tab.id === activeId ? "true" : "false");
    element.title = title;

    const icon = tabIcon(tab);
    const iconNode = element.firstChild;
    if (iconNode.dataset.icon !== icon) {
      iconNode.dataset.icon = icon;
      iconNode.innerHTML = icon;
    }
    const titleNode = element.children[1];
    if (titleNode.textContent !== title) {
      titleNode.textContent = title;
    }
    const close = element.lastChild;
    close.hidden = Boolean(tab.pinned);
    close.setAttribute("aria-label", `${t("closeTab")}: ${title}`);
  }

  function renderTabs(tabs, activeId) {
    const seen = new Set();
    const order = tabs.map((tab) => tab.id).join(",");
    for (const tab of tabs) {
      let element = tabNodes.get(tab.id);
      if (!element) {
        element = buildTab(tab);
        tabNodes.set(tab.id, element);
      }
      updateTab(element, tab, activeId);
      seen.add(tab.id);
    }
    for (const [id, element] of tabNodes) {
      if (!seen.has(id)) {
        element.remove();
        tabNodes.delete(id);
      }
    }
    if (order !== lastOrder) {
      lastOrder = order;
      for (const tab of tabs) {
        tabsEl.append(tabNodes.get(tab.id));
      }
    }
  }

  /* ---------- panels ---------- */

  const panelTitles = {
    bookmarks: "bookmarks",
    history: "history",
    downloads: "downloads",
    settings: "settings",
    menu: "menu",
    site: "site",
  };

  function setPanel(kind) {
    panelKind = kind;
    const open = Boolean(kind);
    document.body.classList.toggle("panel-open", open);
    panel.hidden = !open;
    if (open) {
      panelTitle.textContent = t(panelTitles[kind] || kind);
      panelClear.hidden = kind !== "history" && kind !== "downloads";
      panelClear.textContent = kind === "downloads" ? t("clearDownloads") : t("clearHistory");
      panelBody.scrollTop = 0;
      renderPanel();
    }
  }

  function showPanel(kind) {
    if (panelKind === kind) {
      closePanel();
      return;
    }
    setPanel(kind);
    send({ type: "showPanel", kind });
  }

  function closePanel() {
    if (!panelKind) {
      return;
    }
    setPanel(null);
    send({ type: "closePanel" });
  }

  function renderPanel() {
    if (!panelKind) {
      return;
    }
    if (panelKind === "menu") {
      renderMenu();
    } else if (panelKind === "settings") {
      renderSettings();
    } else if (panelKind === "site") {
      renderSite();
    } else {
      renderList();
    }
  }

  function renderSite() {
    const info = siteInfo || {};
    const list = document.createElement("div");
    list.className = "settings";
    const rows = [
      [t("connection"), info.secure ? t("secure") : t("insecure")],
      [t("engine"), info.engine || "WebKitGTK"],
      [t("memory"), `${info.memoryMb || 0} MB`],
      [t("liveTabsLabel"), String(info.liveTabs || 0)],
      [t("blocked"), String(info.blocked || 0)],
      ["Zoom", `${Math.round((info.zoom || 1) * 100)}%`],
    ];
    for (const [label, value] of rows) {
      const row = document.createElement("div");
      row.className = "setting";
      const left = document.createElement("span");
      left.textContent = label;
      const right = document.createElement("span");
      right.textContent = value;
      right.style.color = "var(--muted)";
      row.append(left, right);
      list.append(row);
    }
    const url = document.createElement("p");
    url.className = "empty";
    url.style.margin = "0";
    url.style.textAlign = "left";
    url.style.wordBreak = "break-all";
    url.textContent = info.url || "";
    list.prepend(url);
    panelBody.replaceChildren(list);
  }

  function filterValue() {
    const input = panelBody.querySelector(".panel-toolbar input");
    return input ? input.value.toLowerCase() : "";
  }

  function renderList() {
    const items =
      panelKind === "bookmarks" ? bookmarks : panelKind === "history" ? historyEntries : downloads;
    const query = filterValue();
    const fragment = document.createDocumentFragment();

    const toolbar = document.createElement("div");
    toolbar.className = "panel-toolbar";
    const search = document.createElement("input");
    search.type = "text";
    search.placeholder = t("search");
    search.value = query;
    search.addEventListener("input", renderList);
    toolbar.append(search);
    fragment.append(toolbar);

    const list = document.createElement("div");
    list.className = "list";

    const filtered = items.filter((item) => {
      if (!query) {
        return true;
      }
      return `${item.title || ""} ${item.url || ""} ${item.path || ""}`
        .toLowerCase()
        .includes(query);
    });

    if (filtered.length === 0) {
      const empty = document.createElement("p");
      empty.className = "empty";
      empty.textContent =
        panelKind === "bookmarks"
          ? t("emptyBookmarks")
          : panelKind === "history"
            ? t("emptyHistory")
            : t("emptyDownloads");
      list.append(empty);
    }

    let lastDay = "";
    for (const item of filtered) {
      if (panelKind === "history") {
        const day = new Date(item.visitedAt * 1000).toDateString();
        if (day !== lastDay) {
          lastDay = day;
          const heading = document.createElement("div");
          heading.className = "menu-section";
          heading.style.margin = "18px 0 4px";
          heading.textContent = day;
          list.append(heading);
        }
      }
      if (panelKind === "downloads") {
        const entry = document.createElement("div");
        entry.className = "entry";
        const title = document.createElement("span");
        title.className = "entry-title";
        const path = item.path || item.url;
        title.textContent = path.split("/").pop() || path;
        const url = document.createElement("span");
        url.className = "entry-url";
        url.textContent = path;
        const meta = document.createElement("span");
        meta.className = "entry-meta";
        meta.textContent = !item.done ? t("downloading") : item.ok ? t("saved") : t("failed");
        entry.append(title, url, meta);
        if (item.done && item.path) {
          const actions = document.createElement("div");
          actions.className = "entry-actions";
          const open = document.createElement("button");
          open.className = "button ghost";
          open.type = "button";
          open.textContent = t("open");
          open.addEventListener("click", () => {
            send({ type: "openDownload", path: item.path, folder: false });
          });
          const folder = document.createElement("button");
          folder.className = "button ghost";
          folder.type = "button";
          folder.textContent = t("showFolder");
          folder.addEventListener("click", () => {
            send({ type: "openDownload", path: item.path, folder: true });
          });
          actions.append(open, folder);
          entry.append(actions);
        }
        list.append(entry);
        continue;
      }

      const entry = document.createElement("button");
      entry.className = "entry";
      entry.type = "button";
      const title = document.createElement("span");
      title.className = "entry-title";
      title.textContent = (item.title && item.title.trim()) || item.url;
      const url = document.createElement("span");
      url.className = "entry-url";
      url.textContent = item.url;
      entry.append(title, url);

      if (panelKind === "history") {
        const meta = document.createElement("span");
        meta.className = "entry-meta";
        meta.textContent = formatTime(item.visitedAt);
        entry.append(meta);
      } else {
        const remove = document.createElement("button");
        remove.className = "icon entry-remove";
        remove.type = "button";
        remove.title = t("remove");
        remove.setAttribute("aria-label", t("remove"));
        remove.innerHTML = icons.close;
        remove.addEventListener("click", (event) => {
          event.stopPropagation();
          send({ type: "removeBookmark", url: item.url });
          showToast(t("bookmarkRemoved"));
        });
        entry.append(remove);
      }

      entry.addEventListener("click", () => {
        setPanel(null);
        send({ type: "openUrl", url: item.url });
      });
      list.append(entry);
    }

    fragment.append(list);
    panelBody.replaceChildren(fragment);
    const searchInput = panelBody.querySelector(".panel-toolbar input");
    if (searchInput && query) {
      searchInput.focus();
      searchInput.setSelectionRange(query.length, query.length);
    }
  }

  function formatTime(seconds) {
    try {
      return new Date(seconds * 1000).toLocaleString(locale);
    } catch {
      return "";
    }
  }

  function menuActions() {
    const tab = (state.tabs || []).find((item) => item.id === state.activeId);
    return [
      ["newTab", "newTab", "newTab"],
      ["newPrivateTab", "newPrivate", "privateTab"],
      ["reopenTab", "reopen", "reopen"],
      ["duplicateTab", "duplicate", "duplicate"],
      ["togglePin", tab && tab.pinned ? "unpin" : "pin", "pin"],
      ["closeTab", "closeTab", "closeTab"],
      ["bookmarks", "bookmarks", "bookmarks"],
      ["history", "history", "history"],
      ["downloads", "downloads", "downloads"],
      ["openFind", "find", "find"],
      ["zoomIn", "zoomIn", "newTab"],
      ["zoomOut", "zoomOut", "newTab"],
      ["zoomReset", "zoomReset", "newTab"],
      ["toggleReader", "reader", "reader"],
      ["print", "print", "print"],
      ["devTools", "devtools", "devtools"],
      ["toggleFullscreen", "fullscreen", "fullscreen"],
      ["toggleSplit", "split", "duplicate"],
      ["site", "site", "settings"],
      ["importBookmarks", "importBookmarks", "downloads"],
      ["unlockCopy", "unlockCopy", "reader"],
      ["clearSiteData", "clearSiteData", "closeTab"],
      ["settings", "settings", "settings"],
    ];
  }

  function runMenuAction(type, id) {
    if (
      type === "bookmarks" ||
      type === "history" ||
      type === "downloads" ||
      type === "settings" ||
      type === "site"
    ) {
      showPanel(type);
      return;
    }
    setPanel(null);
    send({ type: "closePanel" });
    if (type === "togglePin" || type === "closeTab") {
      if (id === null || id === undefined) {
        return;
      }
      send({ type, id });
    } else {
      send({ type });
    }
  }

  function renderMenu() {
    const fragment = document.createDocumentFragment();
    const search = document.createElement("div");
    search.className = "menu-search";
    const input = document.createElement("input");
    input.type = "text";
    input.placeholder = t("searchMenu");
    input.value = menuQuery;
    input.addEventListener("input", () => {
      menuQuery = input.value;
      renderMenu();
      queueSuggest(menuQuery);
    });
    search.append(input);
    fragment.append(search);

    const query = menuQuery.trim().toLowerCase();
    const actions = menuActions().filter(([, label]) =>
      !query || t(label).toLowerCase().includes(query),
    );

    if (actions.length > 0) {
      const heading = document.createElement("div");
      heading.className = "menu-section";
      heading.textContent = t("actions");
      fragment.append(heading);
      const grid = document.createElement("div");
      grid.className = "menu-grid";
      for (const [type, label, icon] of actions) {
        const button = document.createElement("button");
        button.className = "menu-item";
        button.type = "button";
        button.innerHTML = icons[icon] || "";
        const span = document.createElement("span");
        span.textContent = t(label);
        button.append(span);
        button.addEventListener("click", () => runMenuAction(type, state.activeId));
        grid.append(button);
      }
      fragment.append(grid);
    }

    if (suggestions.length > 0 && query) {
      const heading = document.createElement("div");
      heading.className = "menu-section";
      heading.textContent = t("history") + " · " + t("bookmarks");
      fragment.append(heading);
      const list = document.createElement("div");
      list.className = "list";
      for (const entry of suggestions) {
        const button = document.createElement("button");
        button.className = "entry";
        button.type = "button";
        const title = document.createElement("span");
        title.className = "entry-title";
        title.textContent = entry.title || entry.url;
        const url = document.createElement("span");
        url.className = "entry-url";
        url.textContent = entry.url;
        button.append(title, url);
        button.addEventListener("click", () => {
          setPanel(null);
          send({ type: "openUrl", url: entry.url });
        });
        list.append(button);
      }
      fragment.append(list);
    }

    if (!query) {
      const open = (state.tabs || []).filter((tab) => tab.id !== state.activeId);
      if (open.length > 0) {
        const heading = document.createElement("div");
        heading.className = "menu-section";
        heading.textContent = t("openTabs");
        fragment.append(heading);
        const list = document.createElement("div");
        list.className = "list";
        for (const tab of open) {
          const button = document.createElement("button");
          button.className = "entry";
          button.type = "button";
          const title = document.createElement("span");
          title.className = "entry-title";
          title.textContent = (tab.title && tab.title.trim()) || tabFallback(tab);
          const url = document.createElement("span");
          url.className = "entry-url";
          url.textContent = tab.url || t("newTabFallback");
          button.append(title, url);
          button.addEventListener("click", () => {
            setPanel(null);
            send({ type: "activateTab", id: tab.id });
          });
          list.append(button);
        }
        fragment.append(list);
      }
    }

    if (actions.length === 0 && suggestions.length === 0 && query) {
      const empty = document.createElement("p");
      empty.className = "empty";
      empty.textContent = t("noResults");
      fragment.append(empty);
    }

    panelBody.replaceChildren(fragment);
    const searchInput = panelBody.querySelector(".menu-search input");
    if (searchInput) {
      searchInput.focus();
      const length = menuQuery.length;
      searchInput.setSelectionRange(length, length);
    }
  }

  /* ---------- settings ---------- */

  function settingRow(label, hint, control) {
    const row = document.createElement("div");
    row.className = "setting";
    const wrap = document.createElement("div");
    wrap.className = "setting-label";
    const text = document.createElement("span");
    text.textContent = label;
    wrap.append(text);
    if (hint) {
      const small = document.createElement("small");
      small.textContent = hint;
      wrap.append(small);
    }
    row.append(wrap, control);
    return row;
  }

  function switchControl(id, checked) {
    const label = document.createElement("label");
    label.className = "switch";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.id = id;
    input.checked = Boolean(checked);
    const track = document.createElement("span");
    label.append(input, track);
    return label;
  }

  function selectControl(id, value, options) {
    const select = document.createElement("select");
    select.id = id;
    for (const [optionValue, label] of options) {
      const option = document.createElement("option");
      option.value = optionValue;
      option.textContent = label;
      option.selected = value === optionValue;
      select.append(option);
    }
    return select;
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

  function group(title, rows) {
    const section = document.createElement("section");
    section.className = "settings-group";
    const heading = document.createElement("h2");
    heading.textContent = title;
    section.append(heading, ...rows);
    return section;
  }

  function renderSettings() {
    const current = settings || {};
    const form = document.createElement("div");
    form.className = "settings";
    form.id = "settings-form";
    form.addEventListener("change", saveSettings);

    form.append(
      group(t("appearance"), [
        settingRow(
          t("theme"),
          null,
          selectControl("set-theme", current.theme || "system", [
            ["system", t("system")],
            ["light", t("light")],
            ["dark", t("dark")],
          ]),
        ),
        settingRow(
          t("engineLanguage"),
          null,
          selectControl("set-language", current.language || "auto", [
            ["auto", t("auto")],
            ["en", t("english")],
            ["ru", t("russian")],
          ]),
        ),
        settingRow(
          t("searchEngine"),
          null,
          selectControl("set-search", current.searchEngine, [
            ["duckDuckGo", "DuckDuckGo"],
            ["google", "Google"],
            ["bing", "Bing"],
            ["brave", "Brave"],
          ]),
        ),
      ]),
      group(t("privacy"), [
        settingRow(t("blockTrackers"), null, switchControl("set-trackers", current.blockTrackers)),
        settingRow(t("stripParams"), null, switchControl("set-strip", current.stripTrackingParams)),
        settingRow(t("dnt"), null, switchControl("set-dnt", current.doNotTrack)),
        settingRow(t("httpsOnly"), null, switchControl("set-https", current.httpsOnly)),
      ]),
      group(t("performance"), [
        settingRow(t("autoplay"), null, switchControl("set-autoplay", current.blockAutoplay)),
        settingRow(t("userScripts"), null, switchControl("set-scripts", current.userScripts)),
        settingRow(t("restoreSession"), null, switchControl("set-restore", current.restoreSession)),
        settingRow(
          t("liveTabs"),
          null,
          numberControl("set-live", current.maxLiveTabs ?? 6, 2, 20),
        ),
        settingRow(
          t("sleepAfter"),
          null,
          numberControl("set-sleep", current.sleepAfterSeconds ?? 300, 0, 86400),
        ),
      ]),
    );

    const note = document.createElement("p");
    note.className = "empty";
    note.style.margin = "0";
    note.style.textAlign = "left";
    note.textContent = t("settingsNote");
    form.append(note);

    panelBody.replaceChildren(form);
  }

  function saveSettings() {
    if (!document.getElementById("settings-form")) {
      return;
    }
    const value = (id) => document.getElementById(id);
    const next = {
      searchEngine: value("set-search").value,
      theme: value("set-theme").value,
      language: value("set-language").value,
      blockTrackers: value("set-trackers").checked,
      stripTrackingParams: value("set-strip").checked,
      doNotTrack: value("set-dnt").checked,
      httpsOnly: value("set-https").checked,
      blockAutoplay: value("set-autoplay").checked,
      userScripts: value("set-scripts").checked,
      restoreSession: value("set-restore").checked,
      maxLiveTabs: Number(value("set-live").value),
      sleepAfterSeconds: Number(value("set-sleep").value),
    };
    settings = { ...(settings || {}), ...next };
    applyTheme(next.theme);
    applyLocale(next.language);
    send({ type: "updateSettings", settings: next });
  }

  /* ---------- suggestions ---------- */

  let menuQuery = "";
  let suggestTimer = 0;

  function queueSuggest(query) {
    clearTimeout(suggestTimer);
    suggestTimer = setTimeout(() => {
      if (query.trim().length < 2) {
        suggestions = [];
        if (panelKind === "menu") {
          renderMenu();
        }
        return;
      }
      send({ type: "suggest", query });
    }, 120);
  }

  /* ---------- find ---------- */

  function openFind() {
    findVisible = true;
    findbar.hidden = false;
    send({ type: "openFind" });
    findInput.focus();
    findInput.select();
  }

  function closeFind() {
    if (!findVisible) {
      return;
    }
    findVisible = false;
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

  /* ---------- update ---------- */

  function update(next) {
    state = next || {};
    document.body.classList.toggle("loading", Boolean(next.loading));
    back.disabled = !next.canGoBack;
    forward.disabled = !next.canGoForward;

    bookmark.setAttribute("aria-pressed", next.bookmarked ? "true" : "false");
    security.title = next.url || "";

    applyTheme(next.theme || (settings && settings.theme) || "system");
    if (next.language && next.language !== language) {
      applyLocale(next.language);
    } else if (!language) {
      applyLocale("auto");
    }

    renderTabs(Array.isArray(next.tabs) ? next.tabs : [], next.activeId);

    if (document.activeElement !== address) {
      address.value = next.url || "";
    }

    if (next.panel && next.panel !== panelKind) {
      setPanel(next.panel);
    } else if (!next.panel && panelKind) {
      setPanel(null);
    }
  }

  window.zolt = {
    update,
    bookmarks(list) {
      bookmarks = Array.isArray(list) ? list : [];
      if (panelKind === "bookmarks") {
        renderPanel();
      }
    },
    history(list) {
      historyEntries = Array.isArray(list) ? list : [];
      if (panelKind === "history") {
        renderPanel();
      }
    },
    downloads(list) {
      downloads = Array.isArray(list) ? list : [];
      if (panelKind === "downloads") {
        renderPanel();
      }
    },
    settings(value) {
      settings = value || {};
      applyTheme(settings.theme || "system");
      if (panelKind === "settings") {
        renderPanel();
      }
    },
    suggestions(list) {
      suggestions = Array.isArray(list) ? list : [];
      if (panelKind === "menu") {
        renderMenu();
      }
    },
    site(info) {
      siteInfo = info || null;
      if (panelKind === "site") {
        renderPanel();
      }
    },
    importDone(count) {
      showToast(count > 0 ? t("imported", count) : t("importNone"));
    },
    focusFind() {
      findVisible = true;
      findbar.hidden = false;
      findInput.focus();
      findInput.select();
    },
    focusAddress() {
      address.focus();
      address.select();
    },
    toast(message) {
      const key = String(message);
      const value = strings[locale] && strings[locale][key];
      showToast(typeof value === "string" ? value : key);
    },
  };

  /* ---------- events ---------- */

  omnibox.addEventListener("submit", (event) => {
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
  menuButton.addEventListener("click", () => showPanel("menu"));
  bookmark.addEventListener("click", () => send({ type: "toggleBookmark" }));
  findButton.addEventListener("click", openFind);
  downloadsButton.addEventListener("click", () => showPanel("downloads"));
  settingsButton.addEventListener("click", () => showPanel("settings"));

  panelClose.addEventListener("click", closePanel);
  panelBack.addEventListener("click", closePanel);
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
    } else if (event.key === "Escape") {
      event.preventDefault();
      closeFind();
      address.focus();
    }
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      if (panelKind) {
        closePanel();
        return;
      }
      if (!findbar.hidden) {
        closeFind();
        return;
      }
    }

    if (!(event.ctrlKey || event.metaKey) || event.altKey) {
      return;
    }
    const key = event.key.toLowerCase();

    if (event.shiftKey) {
      if (key === "t") {
        event.preventDefault();
        send({ type: "reopenTab" });
      } else if (key === "n") {
        event.preventDefault();
        send({ type: "newPrivateTab" });
      } else if (key === "b") {
        event.preventDefault();
        showPanel("bookmarks");
      } else if (key === "i") {
        event.preventDefault();
        send({ type: "devTools" });
      }
      return;
    }

    if (key === "t") {
      event.preventDefault();
      send({ type: "newTab" });
    } else if (key === "w") {
      event.preventDefault();
      if (state.activeId !== null) {
        send({ type: "closeTab", id: state.activeId });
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
    } else if (key === "h") {
      event.preventDefault();
      showPanel("history");
    } else if (key === "j") {
      event.preventDefault();
      showPanel("downloads");
    } else if (key === "d") {
      event.preventDefault();
      send({ type: "toggleBookmark" });
    } else if (key === "k") {
      event.preventDefault();
      menuQuery = "";
      showPanel("menu");
    } else if (key === "=" || key === "+") {
      event.preventDefault();
      send({ type: "zoomIn" });
    } else if (key === "-") {
      event.preventDefault();
      send({ type: "zoomOut" });
    } else if (key === "0") {
      event.preventDefault();
      send({ type: "zoomReset" });
    } else if (key === "tab") {
      event.preventDefault();
      send({ type: "nextTab" });
    }
  });

  window.addEventListener("error", (event) => {
    send({ type: "uiError", message: String(event.message || "unknown") });
  });

  applyLocale("auto");
  send({ type: "uiReady" });
})();
