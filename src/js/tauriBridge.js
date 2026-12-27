/**
 * Tauri 桌面桥接层
 *
 * 在 Tauri 运行时（window.__TAURI__ 存在）下构造与 Electron preload 同构的
 * window.electronAPI：全部方法通过 invoke('api_call', { channel, args }) 调用
 * src-tauri 里的 Rust 后端，事件通过 Tauri event 映射。
 *
 * 纯浏览器（可访问性 HTTP 页面）没有 __TAURI__，本文件直接返回，
 * 由后面的 apiBridge.js 用 fetch + SSE 构造同样的对象。
 */
(function () {
  'use strict';

  var tauri = window.__TAURI__;
  if (!tauri || !tauri.core || typeof tauri.core.invoke !== 'function') {
    return;
  }

  function detectPlatform() {
    var ua = navigator.userAgent || '';
    if (/Windows/i.test(ua)) return 'win32';
    if (/Mac/i.test(ua)) return 'darwin';
    if (/Linux/i.test(ua)) return 'linux';
    return 'unknown';
  }

  var platform = detectPlatform();
  var pathSep = platform === 'win32' ? '\\' : '/';

  function joinPath() {
    var parts = [];
    for (var i = 0; i < arguments.length; i++) {
      if (arguments[i] && arguments[i].length > 0) parts.push(arguments[i]);
    }
    if (parts.length === 0) return '.';
    var result = parts[0];
    for (var j = 1; j < parts.length; j++) {
      var part = parts[j];
      if (result.slice(-1) === pathSep || part.charAt(0) === pathSep) {
        result += part;
      } else {
        result += pathSep + part;
      }
    }
    return result;
  }

  function api(channel) {
    var args = Array.prototype.slice.call(arguments, 1);
    return tauri.core.invoke('api_call', { channel: channel, args: args });
  }

  function listen(event, callback) {
    var unlisten = null;
    var cancelled = false;
    try {
      var p = tauri.event.listen(event, function (e) {
        try { callback(e && e.payload); } catch (_) { /* ignore */ }
      });
      if (p && typeof p.then === 'function') {
        p.then(function (fn) {
          if (cancelled) {
            try { fn(); } catch (_) {}
          } else {
            unlisten = fn;
          }
        }).catch(function () {});
      }
    } catch (_) { /* 事件不可用时静默降级 */ }
    return function () {
      cancelled = true;
      if (typeof unlisten === 'function') {
        try { unlisten(); } catch (_) {}
        unlisten = null;
      }
    };
  }

  function currentTheme() {
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }

  window.electronAPI = {
    isDev: false,
    platform: platform,
    path: {
      join: joinPath,
      sep: pathSep
    },
    getFilePath: function (file) {
      if (file && file.path) return file.path;
      return Promise.resolve(null);
    },
    folder: {
      checkStructure: function (p) { return api('check-folder-structure', p); },
      hasWritePermission: function (p) { return api('has-write-permission', p); },
      ensureDirectory: function (p) { return api('ensure-directory', p); },
      getInstallDir: function () { return api('get-install-dir'); },
      setInstallDir: function (p) { return api('set-install-dir', p); },
      getInstallDirs: function () { return api('get-install-dirs'); },
      switchInstallDir: function (p) { return api('switch-install-dir', p); },
      removeInstallDir: function (p) { return api('remove-install-dir', p); },
      getUserPaths: function () { return api('get-user-paths'); }
    },
    system: {
      diagnose: function () { return api('diagnose-git'); }
    },
    update: {
      getLocalVersion: function (dir) { return api('get-local-version', dir); },
      getRemoteVersion: function (branch) { return api('get-remote-version', branch); },
      compareVersions: function (a, b) { return api('compare-versions', a, b); },
      firstInstall: function (dir) { return api('first-install', dir); },
      forceOverwrite: function (dir, branch) { return api('force-overwrite', dir, branch); },
      updateApp: function (dir, branch) { return api('update-app', dir, branch); },
      switchBranch: function (dir, branch) { return api('switch-branch', dir, branch); },
      importLocalZip: function (zip) { return api('import-local-zip', zip); },
      getBranch: function () { return api('get-branch'); },
      setBranch: function (branch) { return api('set-branch', branch); },
      onUpdateProgress: function (cb) { return listen('update-progress', cb); },
      onBranchSwitched: function (cb) { return listen('tray-branch-switched', cb); }
    },
    dialog: {
      selectFolder: function () { return api('select-folder'); },
      selectZipFile: function () { return api('select-zip-file'); },
      fetchNotifications: function () { return api('fetch-notifications'); }
    },
    app: {
      reset: function () { return api('app-reset'); },
      restart: function () { return api('app-restart'); },
      uninstall: function () { return api('app-uninstall'); },
      hideWindow: function () { return api('window-hide'); },
      openInstallDir: function () { return api('open-install-dir'); },
      openConfigDir: function () { return api('open-config-dir'); },
      openLogDir: function () { return api('open-log-dir'); },
      clearTempCache: function () { return api('clear-temp-cache'); },
      exportConfigThemes: function () { return api('export-config-themes'); },
      openPath: function (p) { return api('open-path', p); }
    },
    settings: {
      getProxyConfig: function () { return api('get-proxy-config'); },
      setProxyConfig: function (cfg) { return api('set-proxy-config', cfg); },
      getStartupConfig: function () { return api('get-startup-config'); },
      setStartupConfig: function (cfg) { return api('set-startup-config', cfg); },
      getHotkeyConfig: function () { return api('get-hotkey-config'); },
      setHotkeyConfig: function (cfg) { return api('set-hotkey-config', cfg); },
      getAccessibilityConfig: function () { return api('get-accessibility-config'); },
      setAccessibilityConfig: function (cfg) { return api('set-accessibility-config', cfg); },
      regenerateAccessibilityToken: function () { return api('regenerate-accessibility-token'); },
      testProxy: function (cfg) { return api('test-proxy', cfg); },
      onConfigUpdated: function (cb) { return listen('config-updated', cb); }
    },
    httpServer: {
      start: function (cfg) { return api('http-server-start', cfg); },
      stop: function () { return api('http-server-stop'); },
      getStatus: function () { return api('http-server-status'); },
      onStatusChange: function (cb) { return listen('http-server-status-change', cb); }
    },
    appConfig: {
      getAppInfo: function () { return api('get-app-config'); }
    },
    selfUpdate: {
      check: function () { return api('self-update-check'); },
      download: function () { return api('self-update-download'); },
      openDownload: function (p) { return api('self-update-open', p); },
      openAndRelaunch: function (p) { return api('self-update-open-and-relaunch', p); },
      clearPending: function () { return api('self-update-clear-pending'); },
      onProgress: function (cb) { return listen('self-update-progress', cb); }
    },
    theme: {
      onThemeChanged: function (cb) {
        cb(currentTheme());
        try {
          var mq = window.matchMedia('(prefers-color-scheme: dark)');
          var handler = function () { cb(currentTheme()); };
          if (mq.addEventListener) mq.addEventListener('change', handler);
          else if (mq.addListener) mq.addListener(handler);
        } catch (_) {}
      }
    }
  };

  // 拖放 ZIP（Tauri 原生拖放事件，不经过 DOM File 对象）
  listen('tauri://drag-enter', function () {
    if (window.UIManager && window.UIManager.XianShiTuoZhua) window.UIManager.XianShiTuoZhua();
  });
  listen('tauri://drag-over', function () {
    if (window.UIManager && window.UIManager.XianShiTuoZhua) window.UIManager.XianShiTuoZhua();
  });
  listen('tauri://drag-leave', function () {
    if (window.UIManager && window.UIManager.YinCangTuoZhua) window.UIManager.YinCangTuoZhua();
  });
  listen('tauri://drag-drop', function (payload) {
    if (window.UIManager && window.UIManager.YinCangTuoZhua) window.UIManager.YinCangTuoZhua();
    var paths = (payload && payload.paths) || [];
    for (var i = 0; i < paths.length; i++) {
      var p = paths[i];
      if (typeof p === 'string' && p.toLowerCase().slice(-4) === '.zip') {
        if (window.UpdatePage && window.UpdatePage.ChuLiTuoZhuaDaoRu) {
          window.UpdatePage.ChuLiTuoZhuaDaoRu(p);
        }
        break;
      }
    }
  });

  // 外链（官网 / 主题商店 / 历史版本 / 反馈 / mailto）交给系统浏览器打开
  document.addEventListener('click', function (e) {
    var el = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (!el) return;
    var href = el.getAttribute('href') || '';
    if (/^(https?:|mailto:)/i.test(href)) {
      e.preventDefault();
      api('open-external', href).catch(function () {});
    }
  }, true);

  // 告诉后端前端已就绪，可以显示主窗口（避免白屏闪烁）
  var readySent = false;
  function sendReady() {
    if (readySent) return;
    readySent = true;
    api('frontend-ready').catch(function () {});
  }
  window.addEventListener('load', function () { setTimeout(sendReady, 0); });
  setTimeout(sendReady, 800);
})();
