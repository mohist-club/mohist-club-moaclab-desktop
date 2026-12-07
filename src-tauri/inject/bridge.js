// Moaclab 桌面客户端注入脚本：在 moaclab.com 的每个页面加载前运行。
//
// 提供 window.moaclabDesktop 给 Instagram 主题的「客户端模式」使用，并在主题没有
// 接管时提供兜底：系统通知、未读角标、快捷键、站内导航。
(function () {
  "use strict";
  if (!/(^|\.)moaclab\.com$/.test(location.hostname) || window.moaclabDesktop) {
    return;
  }

  var PLATFORM = "__MOACLAB_PLATFORM__";
  var VERSION = "__MOACLAB_VERSION__";
  var IS_MAC = PLATFORM === "macos";

  function invoke(cmd, args) {
    var ipc = window.__TAURI_INTERNALS__;
    if (!ipc) {
      return Promise.resolve();
    }
    return ipc.invoke(cmd, args || {}).catch(function () {});
  }

  // 让主题在第一次渲染前就能识别客户端（CSS 可用 html.moaclab-desktop）。
  // 注入脚本可能在 <html> 元素创建之前运行，所以等它出现再加类名。
  function markRoot() {
    var root = document.documentElement;
    if (!root) {
      return false;
    }
    root.classList.add("moaclab-desktop", "moaclab-desktop--" + PLATFORM);
    root.dataset.moaclabDesktop = VERSION;
    return true;
  }
  if (!markRoot()) {
    new MutationObserver(function (_, observer) {
      if (markRoot()) {
        observer.disconnect();
      }
    }).observe(document, { childList: true });
  }

  // ---------- 侧栏材质：窗口底层铺了哪种玻璃（0.2.0 起） ----------
  // html[data-moaclab-material] 为 glass / vibrancy / mica / none，主题据此决定侧栏是否半透明。
  var material = "none";
  invoke("desktop_material").then(function (m) {
    material = typeof m === "string" ? m : "none";
    function apply() {
      var root = document.documentElement;
      if (!root) {
        return false;
      }
      root.dataset.moaclabMaterial = material;
      return true;
    }
    if (!apply()) {
      document.addEventListener("DOMContentLoaded", apply);
    }
  });

  // ---------- 站内导航：交给 Discourse 的路由，避免整页刷新 ----------
  function go(path) {
    var a = document.createElement("a");
    a.href = path;
    a.style.display = "none";
    (document.body || document.documentElement).appendChild(a);
    a.click();
    a.remove();
  }

  function currentUsername() {
    var el = document.querySelector("meta[name='discourse-current-username']");
    if (el && el.content) {
      return el.content;
    }
    try {
      var user = window.Discourse && window.Discourse.User && window.Discourse.User.current();
      return user && user.username;
    } catch (e) {
      return null;
    }
  }

  var FALLBACK = {
    back: function () { history.back(); },
    forward: function () { history.forward(); },
    reload: function () { location.reload(); },
    home: function () { go("/"); },
    explore: function () { go("/categories"); },
    messages: function () {
      var u = currentUsername();
      go(u ? "/u/" + encodeURIComponent(u) + "/messages" : "/login");
    },
    notifications: function () {
      var u = currentUsername();
      go(u ? "/u/" + encodeURIComponent(u) + "/notifications" : "/login");
    },
    profile: function () {
      var u = currentUsername();
      go(u ? "/u/" + encodeURIComponent(u) + "/summary" : "/login");
    },
    search: function () { go("/search"); },
    "new-topic": function () { go("/new-topic"); },
    // 没有标签栏（主题未接管）时，⌘W / Ctrl+W 关闭窗口
    "close-tab": function () { invoke("desktop_window", { action: "close" }); },
  };

  // 先派发可取消的事件，主题处理了（preventDefault）就不走兜底。
  function command(name) {
    var event = new CustomEvent("moaclab-desktop:command", {
      detail: { command: name },
      cancelable: true,
    });
    if (window.dispatchEvent(event) && FALLBACK[name]) {
      FALLBACK[name]();
    }
  }

  // ---------- 快捷键 ----------
  // macOS：菜单栏处理大部分快捷键，这里只补菜单里没有的 ⌘1–⌘9 和 ⌘⇧[ / ⌘⇧]。
  // Windows：没有菜单栏，全部在这里处理。
  var KEYS = { k: "search", n: "new-topic", r: "reload", w: "close-tab", "\\": "toggle-sidebar" };
  function tabKey(e, mod) {
    if (!mod || e.altKey) {
      return null;
    }
    if (!e.shiftKey && /^Digit[1-9]$/.test(e.code)) {
      return "select-tab-" + e.code.slice(5);
    }
    if (e.shiftKey && e.code === "BracketLeft") {
      return "prev-tab";
    }
    if (e.shiftKey && e.code === "BracketRight") {
      return "next-tab";
    }
    return null;
  }
  window.addEventListener(
    "keydown",
    function (e) {
      var name = null;
      if (IS_MAC) {
        name = tabKey(e, e.metaKey && !e.ctrlKey);
      } else {
        name = tabKey(e, e.ctrlKey && !e.metaKey);
        if (name) {
          // Ctrl+1–9、Ctrl+Shift+[ / ]
        } else if (e.ctrlKey && !e.altKey && !e.metaKey && e.key === "Tab") {
          name = e.shiftKey ? "prev-tab" : "next-tab";
        } else if (e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) {
          name = KEYS[e.key.toLowerCase()] || null;
        } else if (e.altKey && !e.ctrlKey && !e.metaKey) {
          if (e.key === "ArrowLeft") { name = "back"; }
          if (e.key === "ArrowRight") { name = "forward"; }
        } else if (e.key === "F5" && !e.ctrlKey && !e.altKey) {
          name = "reload";
        }
      }
      if (name) {
        e.preventDefault();
        e.stopPropagation();
        command(name);
      }
    },
    true
  );

  // ---------- 系统通知：替换网页 Notification，走原生通知 ----------
  // 客户端里没有 Web Push，去掉 PushManager，让 Discourse 改用桌面通知（站内实时消息触发）。
  try {
    delete window.PushManager;
  } catch (e) {}

  function DesktopNotification(title, options) {
    options = options || {};
    this.title = String(title || "");
    this.body = String(options.body || "");
    this.tag = options.tag || "";
    this.data = options.data;
    this.onclick = this.onclose = this.onerror = this.onshow = null;
    invoke("desktop_notify", { title: this.title, body: this.body });
  }
  DesktopNotification.permission = "granted";
  DesktopNotification.requestPermission = function (callback) {
    if (typeof callback === "function") {
      callback("granted");
    }
    return Promise.resolve("granted");
  };
  DesktopNotification.prototype.close = function () {};
  DesktopNotification.prototype.addEventListener = function () {};
  DesktopNotification.prototype.removeEventListener = function () {};
  window.Notification = DesktopNotification;

  // ---------- 未读角标：主题没有主动设置时，读页面标题里的 “(3) …” ----------
  var badgeFromTheme = false;
  var lastBadge = -1;
  function setBadge(count) {
    count = Math.max(0, parseInt(count, 10) || 0);
    if (count !== lastBadge) {
      lastBadge = count;
      invoke("desktop_set_badge", { count: count });
    }
  }
  function badgeFromTitle() {
    if (badgeFromTheme) {
      return;
    }
    var m = /^\((\d+)\)/.exec(document.title || "");
    setBadge(m ? m[1] : 0);
  }
  document.addEventListener("DOMContentLoaded", function () {
    var title = document.querySelector("title");
    if (title) {
      new MutationObserver(badgeFromTitle).observe(title, { childList: true, characterData: true, subtree: true });
    }
    new MutationObserver(function () {
      var t = document.querySelector("title");
      if (t && t !== title) {
        title = t;
        new MutationObserver(badgeFromTitle).observe(title, { childList: true, characterData: true, subtree: true });
      }
      badgeFromTitle();
    }).observe(document.head, { childList: true });
    badgeFromTitle();
  });

  // ---------- 自动更新：客户端启动时检查，有新版本时通知主题显示“更新”按钮 ----------
  var pendingUpdate = null;
  function updateAvailable(version) {
    if (!version || version === pendingUpdate) {
      return;
    }
    pendingUpdate = String(version);
    window.dispatchEvent(new CustomEvent("moaclab-desktop:update", { detail: { version: pendingUpdate } }));
  }
  function askUpdate() {
    invoke("desktop_update_status").then(updateAvailable, function () {});
  }
  askUpdate();
  document.addEventListener("DOMContentLoaded", askUpdate);

  // ---------- 给主题用的接口 ----------
  // 客户端读出的文件内容：base64 字符串（0.1.10 起）；也接受二进制或数字数组
  function toBytes(data) {
    if (typeof data === "string") {
      var text = atob(data);
      var bytes = new Uint8Array(text.length);
      for (var i = 0; i < text.length; i++) {
        bytes[i] = text.charCodeAt(i);
      }
      return bytes;
    }
    if (Array.isArray(data)) {
      return new Uint8Array(data);
    }
    return data;
  }

  window.moaclabDesktop = Object.freeze({
    platform: PLATFORM,
    version: VERSION,
    // 窗口底层材质：glass / vibrancy / mica / none（异步读出前为 none）
    get material() { return material; },
    command: command,
    minimize: function () { return invoke("desktop_window", { action: "minimize" }); },
    toggleMaximize: function () { return invoke("desktop_window", { action: "toggle-maximize" }); },
    toggleFullscreen: function () { return invoke("desktop_window", { action: "toggle-fullscreen" }); },
    close: function () { return invoke("desktop_window", { action: "close" }); },
    notify: function (title, body) { return invoke("desktop_notify", { title: String(title || ""), body: String(body || "") }); },
    setBadge: function (count) { badgeFromTheme = true; setBadge(count); },
    openExternal: function (url) { return invoke("desktop_open_external", { url: String(url) }); },
    // 有新版本时为版本号，否则为 null；变化时派发 moaclab-desktop:update 事件
    get update() { return pendingUpdate; },
    // 马上检查一次：返回 Promise，有新版本时为版本号（同时派发 moaclab-desktop:update），否则为 null
    checkUpdate: function () {
      return invoke("desktop_update_check").then(function (version) {
        updateAvailable(version);
        return version || null;
      });
    },
    installUpdate: function () { return invoke("desktop_update_install"); },
    // 带格式过滤的系统选文件窗口（macOS 的网页选文件窗口不认 accept）。
    // options: { title, label, extensions: ["step", "stl", ...] }。
    // 返回 Promise：选了文件为 File，取消为 null；格式不对或太大时 reject。
    pickFile: function (options) {
      var ipc = window.__TAURI_INTERNALS__;
      if (!ipc) {
        return Promise.resolve(null);
      }
      options = options || {};
      return ipc
        .invoke("desktop_pick_file", {
          title: options.title ? String(options.title) : null,
          label: options.label ? String(options.label) : null,
          extensions: (options.extensions || []).map(String),
        })
        .then(function (picked) {
          if (!picked) {
            return null;
          }
          return ipc.invoke("desktop_read_picked_file").then(function (data) {
            return new File([toBytes(data)], picked.name);
          });
        });
    },
    _updateAvailable: updateAvailable,
  });
})();
