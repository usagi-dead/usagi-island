// Usagi Island Browser Bridge — connects SoundCloud, Yandex Music & Spotify web players
// to Usagi Island's local WebSocket (ws://127.0.0.1:41937) with zero background CPU overhead.
(function () {
  const WS_URL = "ws://127.0.0.1:41937";
  let ws = null;

  function queryState() {
    const h = location.hostname || "";
    let app = "";
    let liked = false;
    let shuffle = false;
    let repeat = 0;
    let can_shuffle = false;
    let can_repeat = false;
    let volume = null;
    let cover_url = "";

    if (h.includes("soundcloud")) {
      app = "SoundCloud";
      const lb = document.querySelector(".playControls__soundBadge .playbackSoundBadge__like")
        || document.querySelector(".playControls .playbackSoundBadge__like")
        || document.querySelector('.playControls button[aria-label="Like"], .playControls button[aria-label="Unlike"]')
        || document.querySelector(".playControls button.sc-button-like");
      if (lb) liked = lb.classList.contains("sc-button-selected") || lb.getAttribute("aria-pressed") === "true" || lb.getAttribute("aria-label") === "Unlike";
      const sb = document.querySelector(".shuffleControl");
      can_shuffle = !!(sb && !sb.disabled);
      if (sb) shuffle = sb.classList.contains("m-shuffling");
      const rb = document.querySelector(".repeatControl");
      can_repeat = !!(rb && !rb.disabled);
      if (rb) repeat = rb.classList.contains("m-one") ? 2 : (rb.classList.contains("m-all") ? 1 : 0);
      const vb = document.querySelector(".playControls .volume__button, .volume__button");
      const vs = document.querySelector(".playControls .volume__sliderWrapper, .volume__sliderWrapper");
      if (vb && vb.classList.contains("m-muted")) {
        volume = 0.0;
      } else if (vs) {
        const vn = parseFloat(vs.getAttribute("aria-valuenow"));
        const vm = parseFloat(vs.getAttribute("aria-valuemax")) || 1.0;
        if (!isNaN(vn) && vm > 0) volume = Math.max(0, Math.min(1, vn / vm));
      }
      const art = document.querySelector(".playControls__soundBadge .sc-artwork, .playbackSoundBadge__avatar .sc-artwork");
      if (art) {
        const bg = art.style.backgroundImage || getComputedStyle(art).backgroundImage || "";
        const m = bg.match(/url\(["']?(https?:\/\/[^"')]+)["']?\)/i);
        if (m && m[1]) {
          cover_url = m[1].replace(/-t\d+x\d+|-large|-badge|-small|-tiny/i, "-t500x500");
        }
      }
    } else if (h.includes("yandex")) {
      app = "Яндекс Музыка";
      const bar = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"], [class*="PlayerBarDesktop"], [class*="VibePlayerBar"], section[class*="PlayerBar"]');
      const lb = (bar && bar.querySelector('button[data-test-id="LIKE_BUTTON"]'))
        || Array.from(document.querySelectorAll('button[data-test-id="LIKE_BUTTON"]')).pop()
        || document.querySelector('button[aria-label*="Нравится"]');
      if (lb) liked = lb.getAttribute("aria-pressed") === "true" || lb.classList.contains("d-like_on");
      const sb = document.querySelector('button[data-test-id^="SHUFFLE_BUTTON"]') || document.querySelector('button[aria-label*="случайн"], button[aria-label*="Перемеш"]');
      can_shuffle = !!(sb && !sb.disabled);
      if (sb) {
        const sdt = sb.getAttribute("data-test-id") || "";
        shuffle = sdt.includes("_ON") || sb.getAttribute("aria-pressed") === "true";
      }
      const rb = document.querySelector('button[data-test-id^="REPEAT_BUTTON"]') || document.querySelector('button[aria-label*="Повтор"]');
      can_repeat = !!(rb && !rb.disabled);
      if (rb) {
        const rdt = rb.getAttribute("data-test-id") || "";
        const ar = (rb.getAttribute("aria-label") || "").toLowerCase();
        repeat = (rdt.includes("ONE") || ar.includes("трек") || ar.includes("one")) ? 2
          : (rdt.includes("CONTEXT") || rdt.includes("ALL") || rb.getAttribute("aria-pressed") === "true" ? 1 : 0);
      }
    } else if (h.includes("spotify")) {
      app = "Spotify";
      const lb = document.querySelector('button[data-testid="add-button"], button[aria-label*="Save to"], button[aria-label*="Remove from"]');
      if (lb) liked = lb.getAttribute("aria-checked") === "true";
      const sb = document.querySelector('button[data-testid="control-button-shuffle"]');
      can_shuffle = !!(sb && !sb.disabled);
      if (sb) shuffle = sb.getAttribute("aria-checked") === "true";
      const rb = document.querySelector('button[data-testid="control-button-repeat"]');
      can_repeat = !!(rb && !rb.disabled);
      if (rb) {
        const st = rb.getAttribute("aria-checked");
        repeat = st === "mixed" ? 2 : (st === "true" ? 1 : 0);
      }
    }
    const ua = (navigator.userAgent || "").toLowerCase();
    const browser = ua.includes("firefox") ? "firefox"
      : (ua.includes("edg/") ? "edge"
      : (ua.includes("opr/") ? "opera" : "chrome"));
    return { app, browser, liked, shuffle, repeat, can_shuffle, can_repeat, volume, cover_url };
  }

  function findSoundCloudLikeBtn() {
    return document.querySelector(".playControls__soundBadge .playbackSoundBadge__like")
      || document.querySelector(".playControls .playbackSoundBadge__like")
      || document.querySelector('.playControls button[title="Like"], .playControls button[title="Unlike"]')
      || document.querySelector('.playControls button[aria-label="Like"], .playControls button[aria-label="Unlike"]')
      || document.querySelector(".playControls button.sc-button-like");
  }

  function setSoundCloudVolume(val) {
    const v = Math.max(0, Math.min(1, Number(val)));
    const volRoot = document.querySelector(".playControls .volume, .volume");
    const vb = document.querySelector(".playControls .volume__button, .volume__button");
    const vs = document.querySelector(".playControls .volume__sliderWrapper, .volume__sliderWrapper");
    if (v <= 0.005) {
      if (vb && !vb.classList.contains("m-muted")) vb.click();
      setTimeout(pushState, 120);
      return;
    }
    if (vb && vb.classList.contains("m-muted")) vb.click();
    if (volRoot) {
      volRoot.classList.add("expanded");
      const bg = volRoot.querySelector(".volume__sliderBackground");
      const clickAt = (targetV) => {
        if (!bg) return;
        const rect = bg.getBoundingClientRect();
        if (rect.height > 8) {
          const pad = 6;
          const usableH = Math.max(4, rect.height - pad * 2);
          const clientX = rect.left + rect.width * 0.5;
          const clientY = (rect.bottom - pad) - Math.max(0, Math.min(1, targetV)) * usableH;
          const opts = { bubbles: true, cancelable: true, clientX, clientY, button: 0, buttons: 1 };
          bg.dispatchEvent(new MouseEvent("mousedown", opts));
          bg.dispatchEvent(new MouseEvent("mouseup", { ...opts, buttons: 0 }));
        }
      };
      clickAt(v);
      // 1-step precision correction if SoundCloud's internal track padding shifted it slightly
      if (vs) {
        const vn = parseFloat(vs.getAttribute("aria-valuenow"));
        const vm = parseFloat(vs.getAttribute("aria-valuemax")) || 1.0;
        if (!isNaN(vn) && vm > 0) {
          const actual = vn / vm;
          if (Math.abs(actual - v) > 0.01) {
            clickAt(v + (v - actual));
          }
        }
      }
      setTimeout(() => volRoot.classList.remove("expanded"), 60);
    }
    setTimeout(pushState, 150);
  }

  let volTimer = null;
  let pendingVol = null;

  function runCmd(cmd, value) {
    const h = location.hostname || "";
    if (cmd === "set_volume" && h.includes("soundcloud")) {
      pendingVol = value;
      if (volTimer) clearTimeout(volTimer);
      volTimer = setTimeout(() => {
        volTimer = null;
        if (pendingVol !== null) {
          const v = pendingVol;
          pendingVol = null;
          setSoundCloudVolume(v);
        }
      }, 120);
      return;
    }
    let btn = null;
    if (cmd === "toggle_like") {
      if (h.includes("soundcloud")) {
        btn = findSoundCloudLikeBtn();
      } else if (h.includes("yandex")) {
        const bar = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"], [class*="PlayerBarDesktop"], [class*="VibePlayerBar"], section[class*="PlayerBar"]');
        btn = (bar && bar.querySelector('button[data-test-id="LIKE_BUTTON"]'))
          || Array.from(document.querySelectorAll('button[data-test-id="LIKE_BUTTON"]')).pop()
          || document.querySelector('button[aria-label*="Нравится"]');
      } else if (h.includes("spotify")) {
        btn = document.querySelector('button[data-testid="add-button"]');
      }
    } else if (cmd === "toggle_shuffle") {
      if (h.includes("soundcloud")) {
        btn = document.querySelector(".playControls .shuffleControl, .shuffleControl");
      } else if (h.includes("yandex")) {
        btn = document.querySelector('button[data-test-id^="SHUFFLE_BUTTON"]')
          || document.querySelector('button[aria-label*="случайн"], button[aria-label*="Перемеш"]');
      } else if (h.includes("spotify")) {
        btn = document.querySelector('button[data-testid="control-button-shuffle"]');
      }
    } else if (cmd === "toggle_repeat") {
      if (h.includes("soundcloud")) {
        btn = document.querySelector(".playControls .repeatControl, .repeatControl");
      } else if (h.includes("yandex")) {
        btn = document.querySelector('button[data-test-id^="REPEAT_BUTTON"]')
          || document.querySelector('button[aria-label*="Повтор"]');
      } else if (h.includes("spotify")) {
        btn = document.querySelector('button[data-testid="control-button-repeat"]');
      }
    }
    if (btn) {
      btn.click();
      setTimeout(pushState, 220);
    }
  }

  function pushState() {
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(queryState()));
    }
  }

  function connect() {
    try {
      ws = new WebSocket(WS_URL);
      ws.onopen = () => pushState();
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(ev.data);
          if (msg && msg.cmd) runCmd(msg.cmd, msg.value);
        } catch (_) {}
      };
      ws.onclose = () => {
        ws = null;
        setTimeout(connect, 3000);
      };
      ws.onerror = () => {
        try { ws.close(); } catch (_) {}
      };
    } catch (_) {
      setTimeout(connect, 3000);
    }
  }

  connect();
  setInterval(pushState, 1500);
})();
