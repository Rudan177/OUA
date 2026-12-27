window.SettingsPage = {
  init: function() {
    this.bindEvents();
    this._subscribeServerStatus();
  },

  _subscribeServerStatus: function() {
    // 订阅主进程推送的 HTTP server 状态变更
    if (window.electronAPI && window.electronAPI.httpServer) {
      window.electronAPI.httpServer.onStatusChange((status) => {
        this._updateServerStatusIndicator(status);
      });
    }
    // 初始化时立即获取一次状态
    if (window.electronAPI && window.electronAPI.httpServer) {
      window.electronAPI.httpServer.getStatus().then((status) => {
        this._updateServerStatusIndicator(status);
      }).catch(() => {});
    }
  },

  _updateServerStatusIndicator: function(status) {
    const dot = document.getElementById('KeFangWen-ZhuangTai-Dian');
    const text = document.getElementById('KeFangWen-ZhuangTai-WenBen');
    if (!dot || !text) return;

    if (status.enabled) {
      dot.classList.add('YunXingZhong');
      const host = status.host === '0.0.0.0' ? '局域网' : '本机';
      text.textContent = `服务器运行中 (${host}:${status.port})`;
    } else {
      dot.classList.remove('YunXingZhong');
      text.textContent = '服务器未运行';
    }
  },

  bindEvents: function() {
    const sheZhiAnNiu = document.getElementById('AnNiu-SheZhi');
    const sheZhiGuanBi = document.getElementById('SheZhi-GuanBi');
    const sheZhiYingYong = document.getElementById('SheZhi-YingYong');
    const sheZhiHouTui = document.getElementById('SheZhi-HouTui');
    const menuOptions = document.querySelectorAll('.nav-item');

    if (sheZhiAnNiu) {
      sheZhiAnNiu.addEventListener('click', () => this.daKaiSheZhi());
    }

    if (sheZhiGuanBi) {
      sheZhiGuanBi.addEventListener('click', () => this.guanBiSheZhi());
    }

    if (sheZhiYingYong) {
      sheZhiYingYong.addEventListener('click', () => this.yingYongSheZhi());
    }

    if (sheZhiHouTui) {
      sheZhiHouTui.addEventListener('click', () => this.tuiHuiShouCang());
    }

    menuOptions.forEach(option => {
      option.addEventListener('click', () => this.zhanKaiXiangQing(option));
    });

    // 设置菜单搜索过滤
    const souSuo = document.getElementById('SheZhi-SouSuo');
    if (souSuo) {
      souSuo.addEventListener('input', () => {
        const guanJianCi = souSuo.value.trim().toLowerCase();
        document.querySelectorAll('.nav-item').forEach(opt => {
          const mingCheng = (opt.textContent || '').toLowerCase();
          opt.style.display = (!guanJianCi || mingCheng.includes(guanJianCi)) ? '' : 'none';
        });
      });
    }

    const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
    if (sheZhiZheZhao) {
      sheZhiZheZhao.addEventListener('click', (e) => {
        if (e.target === sheZhiZheZhao) {
          this.guanBiSheZhi();
        }
      });
    }

    // ESC 关闭设置弹窗
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') {
        // 正在录入自定义快捷键时，ESC 仅取消录入，不关闭设置弹窗
        if (window.StartupSettings && window.StartupSettings.isRecording && window.StartupSettings.isRecording()) return;
        const zheZhao = document.getElementById('SheZhi-ZheZhao');
        if (zheZhao && zheZhao.classList.contains('JiHuo')) {
          this.guanBiSheZhi();
        }
      }
    });
  },

  zhanKaiXiangQing: async function(option) {
    const target = option.dataset.target;

    document.querySelectorAll('.nav-item').forEach(opt => {
      opt.classList.remove('selected');
    });
    option.classList.add('selected');

    // 隐藏占位符，显示目标详情面板
    const placeholder = document.querySelector('#right-panel-upper .placeholder');
    if (placeholder) placeholder.style.display = 'none';

    document.querySelectorAll('.detail-panel').forEach(p => {
      p.classList.remove('active');
    });
    const panelIdMap = {
      daiLi: 'SheZhi-XiangQing-DaiLi',
      qidong: 'SheZhi-XiangQing-QiDong',
      keFangWenXing: 'SheZhi-XiangQing-KeFangWenXing',
      xitong: 'SheZhi-XiangQing-XiTong',
      guanyu: 'SheZhi-XiangQing-GuanYu'
    };
    const panelId = panelIdMap[target] || 'SheZhi-XiangQing-XiTong';
    const panel = document.getElementById(panelId);
    if (panel) {
      panel.classList.add('active');
      // 移动端：切换右侧面板（仅切换 class，CSS 负责动画）
      const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
      if (sheZhiZheZhao) {
        sheZhiZheZhao.classList.add('right-panel-open');
      }
      // 首次展示时绑定事件
      if (!panel.dataset.bound) {
        this.bindPanelEvents(panel, target);
        panel.dataset.bound = '1';
      }
      // 每次打开时实时读取最新配置（避免缓存过期）
      if (target === 'daiLi') {
        const proxyConfig = await window.electronAPI.settings.getProxyConfig();
        this.tianChongDaiLiPeiZhi(proxyConfig);
      } else if (target === 'keFangWenXing') {
        const accessibilityConfig = await window.electronAPI.settings.getAccessibilityConfig();
        this.tianChongKeFangWenXingPeiZhi(accessibilityConfig);
      } else if (target === 'qidong') {
        // 启动与快捷键面板：由 StartupSettings 独立加载与保存，与更新面板/安装目录解耦
        if (window.StartupSettings && window.StartupSettings.refresh) {
          await window.StartupSettings.refresh();
        }
      }
    }
  },

  bindPanelEvents: function(panel, target) {
    if (target === 'daiLi') {
      this._bindDaiLiPanel(panel);
    } else if (target === 'keFangWenXing') {
      this._bindKeFangWenXingPanel(panel);
    } else if (target === 'xitong') {
      this._bindXiTongPanel(panel);
    }
  },

  _bindXiTongPanel: function(panel) {
    const chongQi = panel.querySelector('#SheZhi-ChongQi');
    const chongZhi = panel.querySelector('#SheZhi-ChongZhi');
    if (chongQi) chongQi.addEventListener('click', () => this.zhiXingChongQi());
    if (chongZhi) chongZhi.addEventListener('click', () => this.zhiXingChongZhi());

    const bindOpen = (id, method, label) => {
      const btn = panel.querySelector('#' + id);
      if (!btn) return;
      btn.addEventListener('click', async () => {
        try {
          await window.electronAPI.app[method]();
        } catch (e) {
          await DialogManager.TiShi('无法打开', (label || '目录') + '打开失败: ' + (e.message || e));
        }
      });
    };
    bindOpen('SheZhi-DaKai-AnZhuang', 'openInstallDir', '安装目录');
    bindOpen('SheZhi-DaKai-PeiZhi', 'openConfigDir', '配置目录');
    bindOpen('SheZhi-DaKai-RiZhi', 'openLogDir', '日志目录');

    const exportBtn = panel.querySelector('#SheZhi-DaoChu-PeiZhi');
    if (exportBtn) {
      exportBtn.addEventListener('click', () => {
        if (window.UpdatePage && window.UpdatePage.DaoChuPeiZhiZhuTi) {
          window.UpdatePage.DaoChuPeiZhiZhuTi();
        }
      });
    }

    const clearBtn = panel.querySelector('#SheZhi-QingLi-HuanCun');
    if (clearBtn) {
      clearBtn.addEventListener('click', async () => {
        const ok = await DialogManager.QueRen('清理缓存', '确定清理临时文件与缓存吗？不会影响配置和已安装的 OOOInterface。');
        if (!ok) return;
        try {
          await window.electronAPI.app.clearTempCache();
          await DialogManager.TiShi('清理完成', '临时文件与缓存已清理。');
        } catch (e) {
          await DialogManager.TiShi('清理失败', e.message || String(e));
        }
      });
    }
  },

  _bindDaiLiPanel: function(panel) {
    const autoSwitch = panel.querySelector('#DaiLi-ZiDong-KaiGuan');
    const manualSwitch = panel.querySelector('#DaiLi-KaiGuan');
    const configBlock = panel.querySelector('#DaiLi-PeiZhi-RongQi');

    // 点击标签或 switch 区域时切换对应开关
    // 点击标签或 switch 区域均可切换开关，但只处理一次
    const handleClick = (e) => {
      // 如果点击的是 switch 容器内的元素，由 .switch handler 处理，跳过 label handler
      if (e.target.closest('.switch') && !e.target.closest('[data-toggle]')) {
        e.stopPropagation();
        const sw = e.target.closest('.switch');
        const cb = sw.querySelector('input[type="checkbox"]');
        if (cb) {
          cb.checked = !cb.checked;
          cb.dispatchEvent(new Event('change'));
        }
        return;
      }
      // label 区域点击
      const label = e.target.closest('[data-toggle]');
      if (!label) return;
      e.stopPropagation();
      const cb = panel.querySelector('#' + label.dataset.toggle);
      if (cb) {
        cb.checked = !cb.checked;
        cb.dispatchEvent(new Event('change'));
      }
    };

    panel.querySelectorAll('[data-toggle], .switch').forEach(el => {
      el.addEventListener('click', handleClick);
    });

    const testBtn = panel.querySelector('#DaiLi-CeShi');
    if (testBtn) {
      testBtn.addEventListener('click', async () => {
        const ipInput = panel.querySelector('#DaiLi-IP');
        const portInput = panel.querySelector('#DaiLi-DuanKou');
        const cfg = {
          autoConfigure: autoSwitch ? autoSwitch.checked : false,
          enabled: manualSwitch ? manualSwitch.checked : false,
          http: '',
          https: ''
        };
        const ip = ipInput ? ipInput.value.trim() : '';
        const port = portInput ? portInput.value.trim() : '';
        if (ip && port) {
          cfg.http = 'http://' + ip + ':' + port;
          cfg.https = cfg.http;
        }
        testBtn.disabled = true;
        const oldText = testBtn.textContent;
        testBtn.textContent = '测试中...';
        try {
          const res = await window.electronAPI.settings.testProxy(cfg);
          if (res && res.ok) {
            await DialogManager.TiShi('连接测试', '连接成功\n耗时：' + (res.latencyMs || 0) + ' ms');
          } else {
            await DialogManager.TiShi('连接测试', '连接失败\n' + ((res && res.message) || '未知错误'));
          }
        } catch (e) {
          await DialogManager.TiShi('连接测试', '测试失败: ' + (e.message || e));
        } finally {
          testBtn.disabled = false;
          testBtn.textContent = oldText;
        }
      });
    }

    if (autoSwitch) {
      autoSwitch.addEventListener('change', async () => {
        const isAuto = autoSwitch.checked;
        if (configBlock) configBlock.classList.add('YinCang');
        // 整个手动区一并隐藏
        const manualGroup = panel.querySelector('#DaiLi-ShouDong-RongQi');
        if (manualGroup) manualGroup.classList.toggle('YinCang', isAuto);
        // 立即保存，避免关闭弹窗后状态丢失
        await window.electronAPI.settings.setProxyConfig({
          autoConfigure: isAuto,
          enabled: manualSwitch ? manualSwitch.checked : false
        });
      });
    }

    if (manualSwitch) {
      manualSwitch.addEventListener('change', async () => {
        if (configBlock) {
          configBlock.classList.toggle('YinCang', !manualSwitch.checked);
        }
        // 立即保存，避免关闭弹窗后状态丢失
        await window.electronAPI.settings.setProxyConfig({
          autoConfigure: autoSwitch ? autoSwitch.checked : false,
          enabled: manualSwitch.checked
        });
      });
    }
  },

  _bindKeFangWenXingPanel: function(panel) {
    const mainSwitch = panel.querySelector('#KeFangWen-XinXi-KaiGuan');
    const configBlock = panel.querySelector('#KeFangWen-XinXi-PeiZhi-RongQi');

    const handleClick = (e) => {
      if (e.target.closest('.switch') && !e.target.closest('[data-toggle]')) {
        e.stopPropagation();
        const sw = e.target.closest('.switch');
        const cb = sw.querySelector('input[type="checkbox"]');
        if (cb && !cb.disabled) {
          cb.checked = !cb.checked;
          cb.dispatchEvent(new Event('change'));
        }
        return;
      }
      const label = e.target.closest('[data-toggle]');
      if (!label) return;
      e.stopPropagation();
      const cb = panel.querySelector('#' + label.dataset.toggle);
      if (cb && !cb.disabled) {
        cb.checked = !cb.checked;
        cb.dispatchEvent(new Event('change'));
      }
    };

    panel.querySelectorAll('[data-toggle], .switch').forEach(el => {
      el.addEventListener('click', handleClick);
    });

    if (mainSwitch) {
      mainSwitch.addEventListener('change', () => {
        const isOn = mainSwitch.checked;
        if (configBlock) configBlock.classList.toggle('YinCang', !isOn);
      });
    }

    // 外部访问开关 → 控制"网页访问地址 / 访问令牌"区块显隐
    const externalSwitch = panel.querySelector('#KeFangWen-WaiBu-KaiGuan');
    const yiShiYongBlock = panel.querySelector('#KeFangWen-YiShiYong-TiShi');
    if (externalSwitch) {
      externalSwitch.addEventListener('change', () => {
        if (yiShiYongBlock) yiShiYongBlock.classList.toggle('YinCang', !externalSwitch.checked);
      });
    }

    // 复制/重新生成令牌按钮
    const tokenCopyBtn = panel.querySelector('#KeFangWen-Token-FuZhi');
    const tokenRegenBtn = panel.querySelector('#KeFangWen-Token-ChongZhi');
    const tokenEditBtn = panel.querySelector('#KeFangWen-Token-Edit');
    const tokenInput = panel.querySelector('#KeFangWen-Token');

    if (tokenEditBtn && tokenInput) {
      tokenEditBtn.addEventListener('click', () => {
        const isReadonly = tokenInput.getAttribute('readonly') !== null;
        tokenInput.setAttribute('readonly', isReadonly ? '' : '');
        // 切换 readonly：去掉则进入编辑，加上则取消编辑
        tokenInput.removeAttribute('readonly');
        tokenEditBtn.title = '保存';
        // 图标换成勾选（保存）
        tokenEditBtn.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z"/></svg>';
        tokenInput.focus();
        tokenInput.select();
      });
      // 失焦时自动退出编辑态并保存
      tokenInput.addEventListener('blur', () => {
        tokenInput.setAttribute('readonly', '');
        tokenEditBtn.title = '编辑';
        tokenEditBtn.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a1 1 0 0 0 0-1.42l-2.83-2.83a1 1 0 0 0-1.42 0L14 4.66l3.75 3.75 2.96-2.96z"/></svg>';
      });
    }

    if (tokenCopyBtn) {
      tokenCopyBtn.addEventListener('click', () => {
        const val = panel.querySelector('#KeFangWen-Token').value;
        if (val) this._fuZhiWenBen(val);
      });
    }
    if (tokenRegenBtn) {
      tokenRegenBtn.addEventListener('click', async () => {
        try {
          const newConfig = await window.electronAPI.settings.regenerateAccessibilityToken();
          this._tianChongKeFangWenXingURLAndToken(panel, newConfig);
        } catch (error) {
          console.error('重新生成令牌失败:', error);
        }
      });
    }
  },

  tianChongKeFangWenXingPeiZhi: function(accessibilityConfig) {
    try {
      const panel = document.querySelector('.detail-panel#SheZhi-XiangQing-KeFangWenXing');
      if (!panel) return;

      const mainSwitch = panel.querySelector('#KeFangWen-XinXi-KaiGuan');
      const tip = panel.querySelector('#KeFangWen-XinXi-TiShi');
      const configBlock = panel.querySelector('#KeFangWen-XinXi-PeiZhi-RongQi');
      const portInput = panel.querySelector('#KeFangWen-DuanKou');
      const externalSwitch = panel.querySelector('#KeFangWen-WaiBu-KaiGuan');
      const interfaceSwitch = panel.querySelector('#KeFangWen-Interface-KaiGuan');
      const yiShiYongBlock = panel.querySelector('#KeFangWen-YiShiYong-TiShi');

      if (mainSwitch) mainSwitch.checked = accessibilityConfig.enabled || false;
      if (portInput) portInput.value = accessibilityConfig.port || 8964;
      if (externalSwitch) externalSwitch.checked = accessibilityConfig.allowExternal || false;
      if (interfaceSwitch) interfaceSwitch.checked = accessibilityConfig.interfaceAccess || false;

      // 填充访问地址与令牌
      this._tianChongKeFangWenXingURLAndToken(panel, accessibilityConfig);

      if (accessibilityConfig.enabled) {
        if (configBlock) configBlock.classList.remove('YinCang');
      } else {
        if (configBlock) configBlock.classList.add('YinCang');
      }
      // 外部访问开启时显示地址/令牌区块，否则隐藏
      if (yiShiYongBlock) yiShiYongBlock.classList.toggle('YinCang', !accessibilityConfig.allowExternal);
    } catch (error) {
      console.error('填充可访问性配置失败:', error);
    }
  },

  _tianChongKeFangWenXingURLAndToken: function(panel, accessibilityConfig) {
    const tokenInput = panel.querySelector('#KeFangWen-Token');
    const tokenEditBtn = panel.querySelector('#KeFangWen-Token-Edit');
    if (tokenInput) tokenInput.value = accessibilityConfig.token || '';
    // 确保输入框处于只读状态，恢复编辑图标
    if (tokenInput) tokenInput.setAttribute('readonly', '');
    if (tokenEditBtn) {
      tokenEditBtn.title = '编辑';
      tokenEditBtn.innerHTML = '<svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor"><path d="M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04a1 1 0 0 0 0-1.42l-2.83-2.83a1 1 0 0 0-1.42 0L14 4.66l3.75 3.75 2.96-2.96z"/></svg>';
    }
  },

  _fuZhiWenBen: async function(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        var ta = document.createElement('textarea');
        ta.value = text;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        var ok = document.execCommand && document.execCommand('copy');
        document.body.removeChild(ta);
        if (!ok) throw new Error('当前环境不支持剪贴板 API');
      }
      if (window.DialogManager) {
        await window.DialogManager.TiShi('已复制', '已复制到剪贴板');
      }
    } catch (e) {
      if (window.DialogManager) {
        await window.DialogManager.TiShi('复制失败', '无法访问剪贴板：' + e.message);
      }
    }
  },

  zhiXingChongQi: async function() {
    const confirmed = await window.DialogManager.QueRen('确认重启', '确定要关闭并重启应用吗？');
    if (confirmed) {
      await window.electronAPI.app.restart();
    }
  },

  zhiXingChongZhi: async function() {
    const result = await window.DialogManager.QueRen('确认恢复出厂设置', '确定要恢复出厂设置吗？此操作将清除所有用户数据和配置，且不可撤销。', {
      QueRenWenBen: '确定',
      QuXiaoWenBen: '取消'
    });

    if (result) {
      try {
        this.guanBiSheZhi();
        await window.electronAPI.app.reset();
        // reset 会关闭窗口并重启应用，后续代码不会执行
      } catch (error) {
        console.error('恢复出厂设置失败:', error);
        await window.DialogManager.TiShi('错误', '恢复出厂设置失败: ' + error.message);
      }
    }
  },

  daKaiSheZhi: async function() {
    try {
      // 打开设置遮罩层
      const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
      sheZhiZheZhao.classList.remove('YinCang');
      setTimeout(() => {
        sheZhiZheZhao.classList.add('JiHuo');
      }, 10);

      // 桌面端默认选中第一个菜单项
      if (window.innerWidth >= 600) {
        const firstMenuOption = document.querySelector('.nav-item[data-target="daiLi"]');
        if (firstMenuOption) {
          await this.zhanKaiXiangQing(firstMenuOption);
        }
      }
    } catch (error) {
      console.error('加载设置失败:', error);
    }
  },

  tianChongDaiLiPeiZhi: function(proxyConfig) {
    try {
      // 取当前激活的代理面板（而非已销毁的 clone）
      const panel = document.querySelector('.detail-panel.active');
      if (!panel) return;

      const autoSwitch = panel.querySelector('#DaiLi-ZiDong-KaiGuan');
      const manualSwitch = panel.querySelector('#DaiLi-KaiGuan');
      const autoTip = panel.querySelector('#DaiLi-ZiDong-TiShi');
      const configBlock = panel.querySelector('#DaiLi-PeiZhi-RongQi');
      const ipInput = panel.querySelector('#DaiLi-IP');
      const portInput = panel.querySelector('#DaiLi-DuanKou');

      const autoOn = proxyConfig.autoConfigure || false;

      if (autoSwitch) autoSwitch.checked = autoOn;
      if (manualSwitch) manualSwitch.checked = proxyConfig.enabled || false;

      if (autoOn) {
        if (configBlock) configBlock.classList.add('YinCang');
        const manualGroup = panel.querySelector('#DaiLi-ShouDong-RongQi');
        if (manualGroup) manualGroup.classList.add('YinCang');
      } else {
        const manualGroup = panel.querySelector('#DaiLi-ShouDong-RongQi');
        if (manualGroup) manualGroup.classList.remove('YinCang');
        if (configBlock) configBlock.classList.toggle('YinCang', !proxyConfig.enabled);
      }

      const proxyUrl = proxyConfig.http || '';
      const parts = proxyUrl.replace(/^https?:\/\//, '').split(':');
      if (ipInput) ipInput.value = parts[0] || '';
      if (portInput) portInput.value = parts[1] || '';
    } catch (error) {
      console.error('填充代理配置失败:', error);
    }
  },

  guanBiSheZhi: function() {
    // 同步保存配置，不阻塞关闭
    this._shouCangHuoDongMianBan();

    const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
    sheZhiZheZhao.classList.remove('right-panel-open');
    sheZhiZheZhao.classList.remove('JiHuo');

    // 模态框淡出动画完成后隐藏元素（与 CSS transition 0.3s 对齐）
    setTimeout(() => {
      sheZhiZheZhao.classList.add('YinCang');
      document.querySelectorAll('.nav-item').forEach(opt => {
        opt.classList.remove('selected');
      });
      document.querySelectorAll('.detail-panel').forEach(p => {
        p.classList.remove('active');
      });
      const placeholder = document.querySelector('#right-panel-upper .placeholder');
      if (placeholder) placeholder.style.display = '';
      const souSuo = document.getElementById('SheZhi-SouSuo');
      if (souSuo) souSuo.value = '';
      document.querySelectorAll('.nav-item').forEach(opt => { opt.style.display = ''; });
    }, 300);
  },

  // 内部方法：仅保存当前激活面板的配置，不清理 UI
  _shouCangHuoDongMianBan: async function() {
    const panel = document.querySelector('.detail-panel.active');
    if (!panel) return;

    try {
      if (panel.id === 'SheZhi-XiangQing-DaiLi') {
        const autoSwitch = panel.querySelector('#DaiLi-ZiDong-KaiGuan');
        const manualSwitch = panel.querySelector('#DaiLi-KaiGuan');
        const ipInput = panel.querySelector('#DaiLi-IP');
        const portInput = panel.querySelector('#DaiLi-DuanKou');

        const proxyConfig = {
          autoConfigure: autoSwitch ? autoSwitch.checked : false,
          enabled: manualSwitch ? manualSwitch.checked : false,
          http: '',
          https: ''
        };

        const ip = ipInput ? ipInput.value.trim() : '';
        const port = portInput ? portInput.value.trim() : '';
        if (ip && port) {
          proxyConfig.http = 'http://' + ip + ':' + port;
          proxyConfig.https = proxyConfig.http;
        }

        await window.electronAPI.settings.setProxyConfig(proxyConfig);
      } else if (panel.id === 'SheZhi-XiangQing-KeFangWenXing') {
        const mainSwitch = panel.querySelector('#KeFangWen-XinXi-KaiGuan');
        const portInput2 = panel.querySelector('#KeFangWen-DuanKou');
        const externalSwitch = panel.querySelector('#KeFangWen-WaiBu-KaiGuan');
        const interfaceSwitch = panel.querySelector('#KeFangWen-Interface-KaiGuan');
        const tokenInput = panel.querySelector('#KeFangWen-Token');

        const accessibilityConfig = {
          enabled: mainSwitch ? mainSwitch.checked : false,
          port: portInput2 ? parseInt(portInput2.value, 10) || 8964 : 8964,
          allowExternal: externalSwitch ? externalSwitch.checked : false,
          interfaceAccess: interfaceSwitch ? interfaceSwitch.checked : false
        };
        if (tokenInput && tokenInput.value.trim()) {
          accessibilityConfig.token = tokenInput.value.trim();
        }

        await window.electronAPI.settings.setAccessibilityConfig(accessibilityConfig);
      }
      // 「系统操作」面板只有按钮，无需保存配置
    } catch (error) {
      console.error('保存设置失败:', error);
    }
  },

  tuiHuiShouCang: function() {
    const sheZhiZheZhao = document.getElementById('SheZhi-ZheZhao');
    sheZhiZheZhao.classList.remove('right-panel-open');
    // 动画完成后清理选中状态
    setTimeout(() => {
      document.querySelectorAll('.nav-item').forEach(opt => {
        opt.classList.remove('selected');
      });
      document.querySelectorAll('.detail-panel').forEach(p => {
        p.classList.remove('active');
      });
      const placeholder = document.querySelector('#right-panel-upper .placeholder');
      if (placeholder) placeholder.style.display = '';
    }, 300);
  },

  yingYongSheZhi: async function() {
    try {
      // 保存当前激活面板的配置
      await this._shouCangHuoDongMianBan();
      this.guanBiSheZhi();
    } catch (error) {
      console.error('保存设置失败:', error);
    }
  }
};
