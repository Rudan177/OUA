/**
 * 启动与快捷键设置（位于「设置 → 启动与快捷键」）
 *
 * 从更新面板移出：开机自启动、快捷键启动及其热键自定义。
 * 这些设置与安装目录 / 版本完全解耦，更新面板切换、增删安装目录时不会重新加载或改变这里的开关状态。
 */
(function () {
  'use strict';

  const KaiGuanKaiJiQiDong = document.getElementById('KaiGuan-KaiJiQiDong');
  const KaiGuanZuiXiaoHuaTuoPan = document.getElementById('KaiGuan-ZuiXiaoHua-TuoPan');
  const KaiGuanZiDongGengXin = document.getElementById('KaiGuan-ZiDong-GengXin');
  const KaiGuanQingLiangMoShi = document.getElementById('KaiGuan-QingLiang-MoShi');
  const QingLiangMoShiLieBiao = document.getElementById('QingLiang-MoShi-LieBiao');
  const KaiGuanReJian = document.getElementById('KaiGuan-ReJian');
  const ReJianPeiZhiRongQi = document.getElementById('ReJian-PeiZhi-RongQi');
  const ReJianXianShi = document.getElementById('ReJian-XianShi');
  const AnNiuReJianZiDingYi = document.getElementById('AnNiu-ReJian-ZiDingYi');
  const AnNiuReJianChongZhi = document.getElementById('AnNiu-ReJian-ChongZhi');

  let QiDongPeiZhi = {
    launchOnBoot: false,
    minimizeToTray: false,
    autoUpdate: false,
    lightweightMode: false
  };
  let ReJianZhuangTai = {
    enabled: false,
    openWindow: 'Ctrl+Shift+O'
  };
  let ReJianLuRuZhong = false;
  let YiBangDing = false;

  /** 合并保存启动配置：仅修改 patch 中的字段，不覆盖其他开关（例如更新面板里的最小化到托盘） */
  async function BaoCunQiDongPeiZhi(patch) {
    const latest = await window.electronAPI.settings.getStartupConfig();
    QiDongPeiZhi = Object.assign({
      launchOnBoot: false,
      minimizeToTray: false,
      autoUpdate: false,
      lightweightMode: false
    }, latest || {}, patch || {});
    await window.electronAPI.settings.setStartupConfig({
      launchOnBoot: !!QiDongPeiZhi.launchOnBoot,
      minimizeToTray: !!QiDongPeiZhi.minimizeToTray,
      autoUpdate: !!QiDongPeiZhi.autoUpdate,
      lightweightMode: !!QiDongPeiZhi.lightweightMode
    });
  }

  async function BaoCunReJianSheZhi() {
    await window.electronAPI.settings.setHotkeyConfig({
      enabled: !!ReJianZhuangTai.enabled,
      openWindow: ReJianZhuangTai.openWindow || 'Ctrl+Shift+O'
    });
  }

  function GengXinReJianXianShi() {
    if (ReJianXianShi) {
      ReJianXianShi.textContent = ReJianZhuangTai.openWindow || 'Ctrl+Shift+O';
    }
  }

  function GengXinReJianPeiZhiKeJian() {
    if (!ReJianPeiZhiRongQi) return;
    if (ReJianZhuangTai.enabled) {
      ReJianPeiZhiRongQi.classList.add('ZhanKai');
    } else {
      ReJianPeiZhiRongQi.classList.remove('ZhanKai');
      if (ReJianLuRuZhong) QuXiaoLuRu();
    }
  }

  /** 从后端加载启动与热键配置（只刷新本面板控件） */
  async function Jiazai() {
    if (!window.electronAPI || !window.electronAPI.settings) return;
    try {
      const startupConfig = await window.electronAPI.settings.getStartupConfig();
      QiDongPeiZhi = Object.assign({
        launchOnBoot: false,
        minimizeToTray: false,
        autoUpdate: false,
        lightweightMode: false
      }, startupConfig || {});
      if (KaiGuanKaiJiQiDong && document.activeElement !== KaiGuanKaiJiQiDong) {
        KaiGuanKaiJiQiDong.checked = !!QiDongPeiZhi.launchOnBoot;
      }
      if (KaiGuanZuiXiaoHuaTuoPan) KaiGuanZuiXiaoHuaTuoPan.checked = !!QiDongPeiZhi.minimizeToTray;
      if (KaiGuanZiDongGengXin) KaiGuanZiDongGengXin.checked = !!QiDongPeiZhi.autoUpdate;
      if (KaiGuanQingLiangMoShi) KaiGuanQingLiangMoShi.checked = !!QiDongPeiZhi.lightweightMode;
      GengXinQingLiangMoShiKeJian();

      const hotkeyConfig = await window.electronAPI.settings.getHotkeyConfig();
      const jiuZhuangTai = ReJianZhuangTai;
      ReJianZhuangTai = {
        enabled: !!(hotkeyConfig && hotkeyConfig.enabled),
        openWindow: (hotkeyConfig && hotkeyConfig.openWindow) || 'Ctrl+Shift+O'
      };
      // 正在录入新快捷键时不打断录入
      if (ReJianLuRuZhong) {
        ReJianZhuangTai.openWindow = jiuZhuangTai.openWindow || ReJianZhuangTai.openWindow;
        return;
      }
      if (KaiGuanReJian) KaiGuanReJian.checked = ReJianZhuangTai.enabled;
      GengXinReJianXianShi();
      GengXinReJianPeiZhiKeJian();
    } catch (e) {
      console.error('加载启动与快捷键配置失败:', e);
    }
  }

  /** 轻量模式仅 Windows / Linux 支持，且需开启最小化到托盘后才显示 */
  function GengXinQingLiangMoShiKeJian() {
    if (!QingLiangMoShiLieBiao) return;
    const zhiChiPingTai = !window.electronAPI || window.electronAPI.platform === 'win32' || window.electronAPI.platform === 'linux';
    const tuoPanKaiQi = !!(KaiGuanZuiXiaoHuaTuoPan && KaiGuanZuiXiaoHuaTuoPan.checked);
    QingLiangMoShiLieBiao.classList.toggle('YinCang', !zhiChiPingTai || !tuoPanKaiQi);
  }

  // ---------------- 热键录入 ----------------

  function ZhuanHuanJianZuHe(e) {
    const xiuShiJian = [];
    if (e.ctrlKey) xiuShiJian.push('Ctrl');
    if (e.altKey) xiuShiJian.push('Alt');
    if (e.shiftKey) xiuShiJian.push('Shift');
    if (e.metaKey) xiuShiJian.push('Super');
    if (xiuShiJian.length === 0) return null;

    const keyCode = e.key;
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(keyCode)) return null;

    let anJian;
    if (/^[a-zA-Z]$/.test(keyCode)) {
      anJian = keyCode.toUpperCase();
    } else if (/^[0-9]$/.test(keyCode)) {
      anJian = keyCode;
    } else if (/^F([1-9]|1[0-2])$/.test(keyCode)) {
      anJian = keyCode;
    } else {
      return null;
    }
    return [...xiuShiJian, anJian].join('+');
  }

  function KaiShiLuRu() {
    ReJianLuRuZhong = true;
    if (AnNiuReJianZiDingYi) {
      AnNiuReJianZiDingYi.classList.add('LuRuZhong');
      AnNiuReJianZiDingYi.textContent = '取消';
    }
    if (ReJianXianShi) {
      ReJianXianShi.classList.add('LuRuZhong');
      ReJianXianShi.textContent = '按下新组合…';
    }
  }

  function QuXiaoLuRu() {
    ReJianLuRuZhong = false;
    if (AnNiuReJianZiDingYi) {
      AnNiuReJianZiDingYi.classList.remove('LuRuZhong');
      AnNiuReJianZiDingYi.textContent = '改';
    }
    if (ReJianXianShi) {
      ReJianXianShi.classList.remove('LuRuZhong');
      ReJianXianShi.textContent = ReJianZhuangTai.openWindow || 'Ctrl+Shift+O';
    }
  }

  // ---------------- 事件绑定 ----------------

  function BangDing() {
    if (YiBangDing) return;
    YiBangDing = true;

    if (KaiGuanKaiJiQiDong) {
      KaiGuanKaiJiQiDong.addEventListener('change', async () => {
        await BaoCunQiDongPeiZhi({ launchOnBoot: KaiGuanKaiJiQiDong.checked });
      });
    }

    if (KaiGuanZuiXiaoHuaTuoPan) {
      KaiGuanZuiXiaoHuaTuoPan.addEventListener('change', async () => {
        await BaoCunQiDongPeiZhi({ minimizeToTray: KaiGuanZuiXiaoHuaTuoPan.checked });
        GengXinQingLiangMoShiKeJian();
      });
    }

    if (KaiGuanZiDongGengXin) {
      KaiGuanZiDongGengXin.addEventListener('change', async () => {
        await BaoCunQiDongPeiZhi({ autoUpdate: KaiGuanZiDongGengXin.checked });
      });
    }

    if (KaiGuanQingLiangMoShi) {
      KaiGuanQingLiangMoShi.addEventListener('change', async () => {
        const isLightweight = KaiGuanQingLiangMoShi.checked;
        // 开启轻量模式时，自动启用最小化到托盘
        if (isLightweight && KaiGuanZuiXiaoHuaTuoPan) {
          KaiGuanZuiXiaoHuaTuoPan.checked = true;
        }
        await BaoCunQiDongPeiZhi({
          lightweightMode: isLightweight,
          minimizeToTray: KaiGuanZuiXiaoHuaTuoPan ? KaiGuanZuiXiaoHuaTuoPan.checked : false
        });
        GengXinQingLiangMoShiKeJian();
      });
    }

    if (KaiGuanReJian) {
      KaiGuanReJian.addEventListener('change', async () => {
        ReJianZhuangTai.enabled = KaiGuanReJian.checked;
        GengXinReJianPeiZhiKeJian();
        await BaoCunReJianSheZhi();
      });
    }

    if (AnNiuReJianZiDingYi) {
      AnNiuReJianZiDingYi.addEventListener('click', () => {
        if (ReJianLuRuZhong) QuXiaoLuRu();
        else KaiShiLuRu();
      });
    }

    if (AnNiuReJianChongZhi) {
      AnNiuReJianChongZhi.addEventListener('click', async () => {
        ReJianZhuangTai.openWindow = 'Ctrl+Shift+O';
        GengXinReJianXianShi();
        await BaoCunReJianSheZhi();
        if (ReJianLuRuZhong) QuXiaoLuRu();
      });
    }

    // 设置面板内点击标签也可切换开关
    const panel = document.getElementById('SheZhi-XiangQing-QiDong');
    if (panel) {
      panel.querySelectorAll('[data-toggle]').forEach((label) => {
        label.addEventListener('click', () => {
          const cb = panel.querySelector('#' + label.dataset.toggle);
          if (cb) {
            cb.checked = !cb.checked;
            cb.dispatchEvent(new Event('change'));
          }
        });
      });
    }

    document.addEventListener('keydown', async (e) => {
      // 1. 热键录入模式：捕获组合键并保存
      if (ReJianLuRuZhong) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (e.key === 'Escape') {
          QuXiaoLuRu();
          return;
        }
        const zuHe = ZhuanHuanJianZuHe(e);
        if (zuHe) {
          ReJianZhuangTai.openWindow = zuHe;
          GengXinReJianXianShi();
          await BaoCunReJianSheZhi();
          QuXiaoLuRu();
        }
        return;
      }

      // 2. ESC 隐藏窗口：仅当快捷键启动开启且开启「最小化到托盘」时生效
      if (e.key !== 'Escape' || !ReJianZhuangTai.enabled) return;

      const duiHuaZheZhao = document.getElementById('DuiHua-ZheZhao');
      if (duiHuaZheZhao && duiHuaZheZhao.classList.contains('JiHuo')) return;
      const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
      if (sheZhiZheZhao && sheZhiZheZhao.classList.contains('JiHuo')) return;
      const renJiZheZhao = document.querySelector('.RenJi-YanZheng-ZheZhao');
      if (renJiZheZhao && renJiZheZhao.classList.contains('JiHuo')) return;
      const jianCeZheZhao = document.querySelector('.JianCe-ZheZhao');
      if (jianCeZheZhao && jianCeZheZhao.classList.contains('JiHuo')) return;

      if (!QiDongPeiZhi.minimizeToTray) {
        // 托盘自动刷新时兜底读取一次最新配置
        try {
          const latest = await window.electronAPI.settings.getStartupConfig();
          QiDongPeiZhi = Object.assign(QiDongPeiZhi, latest || {});
        } catch (_) { /* ignore */ }
        if (!QiDongPeiZhi.minimizeToTray) return;
      }
      e.preventDefault();
      await window.electronAPI.app.hideWindow();
    });
  }

  // 监听外部配置变化（托盘 / CLI 改写 config.json），仅刷新本面板
  if (window.electronAPI && window.electronAPI.settings && window.electronAPI.settings.onConfigUpdated) {
    window.electronAPI.settings.onConfigUpdated(() => {
      Jiazai();
    });
  }

  function init() {
    BangDing();
    Jiazai();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }

  window.StartupSettings = {
    init,
    refresh: Jiazai,
    isRecording: () => ReJianLuRuZhong,
    cancelRecording: QuXiaoLuRu
  };
})();
