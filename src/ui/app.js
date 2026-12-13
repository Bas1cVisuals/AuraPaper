(() => {
  let state = {
    wallpapers: [],
    active_wallpaper_id: null,
    per_monitor: {},
    monitors: [],
    settings: {
      fit_mode: "fill",
      theme: "dark",
      muted: true,
      volume: 0.4,
      pause_on_fullscreen: true,
      pause_on_battery: true,
      eco_mode: false,
      launch_on_startup: false,
      start_minimized: true,
      apply_to_all: true,
    },
    pause_reason: "none",
    has_live: false,
    last_error: null,
  };

  let filter = "all";
  let query = "";
  let selectedMonitor = "all";

  const $ = (id) => document.getElementById(id);

  function post(type, payload = {}) {
    window.ipc.postMessage(JSON.stringify({ type, ...payload }));
  }

  function thumbUrl(item) {
    if (!item || !item.thumb_name) return null;
    return `/thumb/${encodeURIComponent(item.thumb_name)}`;
  }

  function getActiveForSelection() {
    if (state.settings.apply_to_all || selectedMonitor === "all") {
      return state.wallpapers.find((w) => w.id === state.active_wallpaper_id) || null;
    }
    const id = state.per_monitor[selectedMonitor] || state.active_wallpaper_id;
    return state.wallpapers.find((w) => w.id === id) || null;
  }

  function renderStatus() {
    const pill = $("status-pill");
    pill.className = "status-pill";
    pill.title = "";

    if (state.last_error) {
      pill.textContent = "Playback Error";
      pill.title = state.last_error;
      pill.classList.add("paused");
      return;
    }

    if (state.has_live) {
      if (state.pause_reason === "none") {
        pill.textContent = "Live · Playing";
        pill.classList.add("live");
      } else {
        const labelMap = {
          manual: "Paused",
          fullscreen: "Paused · Fullscreen",
          battery: "Paused · Battery",
          session_locked: "Paused · Locked",
        };
        pill.textContent = labelMap[state.pause_reason] || "Paused";
        pill.classList.add("paused");
      }
    } else if (state.active_wallpaper_id) {
      pill.textContent = "Static · 0% GPU";
    } else {
      pill.textContent = "Idle";
    }
  }

  function renderMonitors() {
    const sel = $("monitor-select");
    const prev = selectedMonitor;
    sel.innerHTML = "";

    if (state.settings.apply_to_all) {
      const opt = document.createElement("option");
      opt.value = "all";
      opt.textContent = `All Displays (${state.monitors.length || 1})`;
      sel.appendChild(opt);
      selectedMonitor = "all";
    } else {
      state.monitors.forEach((m, idx) => {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = `Display ${idx + 1} (${m.width}×${m.height})${m.is_primary ? " · Primary" : ""}`;
        sel.appendChild(opt);
      });
      if (state.monitors.some((m) => m.id === prev)) {
        selectedMonitor = prev;
      } else if (state.monitors.length > 0) {
        selectedMonitor = state.monitors[0].id;
      }
      sel.value = selectedMonitor;
    }
  }

  function renderGrid() {
    const grid = $("grid");
    const empty = $("empty-state");
    const activeItem = getActiveForSelection();

    const items = state.wallpapers.filter((item) => {
      if (filter !== "all" && item.kind !== filter) return false;
      if (query && !item.name.toLowerCase().includes(query)) return false;
      return true;
    });

    if (state.wallpapers.length === 0) {
      grid.innerHTML = "";
      empty.classList.remove("hidden");
      return;
    }

    empty.classList.add("hidden");
    grid.innerHTML = "";

    items.forEach((item) => {
      const isActive = activeItem && activeItem.id === item.id;
      const card = document.createElement("div");
      card.className = `card${isActive ? " active" : ""}`;
      card.onclick = () => {
        post("apply", {
          id: item.id,
          monitor_id: state.settings.apply_to_all ? null : selectedMonitor,
        });
      };

      const wrap = document.createElement("div");
      wrap.className = "thumb-wrap";

      const url = thumbUrl(item);
      if (url) {
        const img = document.createElement("img");
        img.src = url;
        img.loading = "lazy";
        img.alt = item.name;
        wrap.appendChild(img);
      } else {
        const fb = document.createElement("div");
        fb.className = "thumb-fallback";
        fb.textContent = item.kind === "video" ? "LIVE VIDEO" : "IMAGE";
        wrap.appendChild(fb);
      }

      const badge = document.createElement("span");
      badge.className = `kind-badge ${item.kind}`;
      badge.textContent = item.kind === "video" ? "LIVE" : "STATIC";
      wrap.appendChild(badge);

      const rm = document.createElement("button");
      rm.className = "remove-btn";
      rm.title = "Remove from library";
      rm.textContent = "✕";
      rm.onclick = (e) => {
        e.stopPropagation();
        post("remove", { id: item.id });
      };
      wrap.appendChild(rm);

      const footer = document.createElement("div");
      footer.className = "card-footer";

      const title = document.createElement("div");
      title.className = "card-title";
      title.textContent = item.name;
      footer.appendChild(title);

      if (isActive) {
        const dot = document.createElement("div");
        dot.className = "active-dot";
        footer.appendChild(dot);
      }

      card.appendChild(wrap);
      card.appendChild(footer);
      grid.appendChild(card);
    });
  }

  function renderDock() {
    const active = getActiveForSelection();
    $("dock-title").textContent = active ? active.name : "No wallpaper active";

    const thumbEl = $("dock-thumb");
    const url = thumbUrl(active);
    thumbEl.style.backgroundImage = url ? `url("${url}")` : "none";

    document.querySelectorAll(".seg-btn").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.fit === state.settings.fit_mode);
    });

    const playBtn = $("play-pause-btn");
    const muteBtn = $("mute-btn");
    const volSlider = $("volume-slider");

    playBtn.disabled = !state.has_live;
    muteBtn.disabled = !state.has_live;
    volSlider.disabled = !state.has_live;

    playBtn.textContent = state.pause_reason === "none" ? "Pause" : "Resume";
    muteBtn.textContent = state.settings.muted ? "Muted" : "Audio On";
    volSlider.value = Math.round((state.settings.volume ?? 0.4) * 100);
  }

  function renderTheme() {
    const theme = state.settings.theme === "light" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", theme);
    $("theme-icon-sun").classList.toggle("hidden", theme === "light");
    $("theme-icon-moon").classList.toggle("hidden", theme === "dark");
    document.querySelectorAll(".theme-opt").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.themeOpt === theme);
    });
  }

  function renderSettings() {
    $("opt-startup").checked = !!state.settings.launch_on_startup;
    $("opt-fullscreen").checked = !!state.settings.pause_on_fullscreen;
    $("opt-battery").checked = !!state.settings.pause_on_battery;
    $("opt-eco").checked = !!state.settings.eco_mode;
    $("opt-all-monitors").checked = !!state.settings.apply_to_all;
    $("opt-start-min").checked = !!state.settings.start_minimized;
  }

  function renderAll() {
    renderTheme();
    renderStatus();
    renderMonitors();
    renderGrid();
    renderDock();
    renderSettings();
  }

  window.__AURAPAPER_SYNC__ = (next) => {
    state = next;
    renderAll();
  };

  window.__AURAPAPER_DRAG__ = (active) => {
    $("drop-overlay").classList.toggle("hidden", !active);
  };

  // Wire controls
  document.querySelectorAll(".filter-btn").forEach((btn) => {
    btn.onclick = () => {
      filter = btn.dataset.filter;
      document.querySelectorAll(".filter-btn").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      renderGrid();
    };
  });

  $("search-input").oninput = (e) => {
    query = e.target.value.trim().toLowerCase();
    renderGrid();
  };

  $("add-btn").onclick = () => post("pick_files");
  $("empty-add-btn").onclick = () => post("pick_files");

  $("monitor-select").onchange = (e) => {
    selectedMonitor = e.target.value;
    renderGrid();
    renderDock();
  };

  document.querySelectorAll(".seg-btn").forEach((btn) => {
    btn.onclick = () => post("update_settings", { fit_mode: btn.dataset.fit });
  });

  $("play-pause-btn").onclick = () => post("toggle_pause");
  $("mute-btn").onclick = () => post("update_settings", { muted: !state.settings.muted });
  $("volume-slider").oninput = (e) => {
    post("update_settings", { volume: Number(e.target.value) / 100 });
  };
  $("clear-btn").onclick = () => post("stop_live");

  $("theme-btn").onclick = () => {
    const next = state.settings.theme === "light" ? "dark" : "light";
    post("update_settings", { theme: next });
  };

  document.querySelectorAll(".theme-opt").forEach((btn) => {
    btn.onclick = () => post("update_settings", { theme: btn.dataset.themeOpt });
  });

  $("settings-btn").onclick = () => $("settings-modal").classList.remove("hidden");
  $("settings-close").onclick = () => $("settings-modal").classList.add("hidden");
  document.querySelector(".modal-backdrop").onclick = () =>
    $("settings-modal").classList.add("hidden");

  $("opt-startup").onchange = (e) =>
    post("update_settings", { launch_on_startup: e.target.checked });
  $("opt-fullscreen").onchange = (e) =>
    post("update_settings", { pause_on_fullscreen: e.target.checked });
  $("opt-battery").onchange = (e) =>
    post("update_settings", { pause_on_battery: e.target.checked });
  $("opt-eco").onchange = (e) =>
    post("update_settings", { eco_mode: e.target.checked });
  $("opt-all-monitors").onchange = (e) =>
    post("update_settings", { apply_to_all: e.target.checked });
  $("opt-start-min").onchange = (e) =>
    post("update_settings", { start_minimized: e.target.checked });

  post("ready");
})();
