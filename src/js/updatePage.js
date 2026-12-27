/**
 * 更新页面逻辑（多版本 / 多安装目录管理 + 新版更新面板）
 *
 * 说明：开机自启动与快捷键启动已移至「设置 → 启动与快捷键」(startupSettings.js)，
 * 本模块只负责更新面板自身（安装目录切换、版本展示、通道分支、更新操作、附加开关），
 * 切换/增删安装目录时不会触碰启动与快捷键面板的控件状态。
 */
(function () {
  const DangQianBanBen = document.getElementById('DangQian-BanBen');
  const YuanChengBanBen = document.getElementById('YuanCheng-BanBen');
  const YuanChengBanBenHang = document.getElementById('YuanCheng-BanBen-Hang');
  const YuanChengFenZhiHang = document.getElementById('YuanCheng-FenZhi-Hang');
  const GengXinZhuangTaiWenBen = document.getElementById('GengXin-ZhuangTai-WenBen');
  const GengXinJinDu = document.getElementById('GengXin-JinDu');
  const AnNiuJianChaGengXin = document.getElementById('AnNiu-JianCha-GengXin');
  const AnNiuGengXin = document.getElementById('AnNiu-GengXin');
  const AnNiuXieZai = document.getElementById('AnNiu-XieZai');
  const AnNiuYuanCheng = document.getElementById('AnNiu-YuanCheng');
  const AnNiuBenDi = document.getElementById('AnNiu-BenDi');
  const AnNiuChangQiZhiChiBan = document.getElementById('AnNiu-ChangQiZhiChiBan');
  const AnNiuZhengShiBan = document.getElementById('AnNiu-ZhengShiBan');
  const AnNiuChangXianBan = document.getElementById('AnNiu-ChangXianBan');
  const AnZhuangLuJingXianShi = document.getElementById('AnZhuang-LuJing-XianShi');
  const AnNiuGengHuanLuJing = document.getElementById('AnNiu-GengHuan-LuJing');
  const AnNiuTianJiaMuLu = document.getElementById('AnNiu-TianJia-MuLu');
  const CeLanMuLu = document.getElementById('CeLan-MuLu');
  const CeLanMuLuKong = document.getElementById('CeLan-MuLu-Kong');
  const DangQianLuJingEl = document.getElementById('DangQian-LuJing');
  const DangQianTongDaoBiaoQian = document.getElementById('DangQian-TongDao-BiaoQian');
  const YuanChengFenZhiBiaoQian = document.getElementById('YuanCheng-FenZhi-BiaoQian');
  const YuanChengZhuangTaiWenBen = document.getElementById('YuanCheng-ZhuangTai-WenBen');
  const AaTouBuZhuangTai = document.getElementById('Aa-TouBu-ZhuangTai');

  // 更新面板附加开关（仅保留与更新行为相关的开关）
  const KaiGuanZuiXiaoHuaTuoPan = document.getElementById('KaiGuan-ZuiXiaoHua-TuoPan');
  const KaiGuanZiDongGengXin = document.getElementById('KaiGuan-ZiDong-GengXin');
  const KaiGuanQingLiangMoShi = document.getElementById('KaiGuan-QingLiang-MoShi');
  const QingLiangMoShiLieBiao = document.getElementById('QingLiang-MoShi-LieBiao');

  const AnNiuZuoCebian = document.getElementById('AnNiu-Zuo-Cebian');
  const AnNiuYouCebian = document.getElementById('AnNiu-You-Cebian');
  const ZuoMianBan = document.getElementById('Zuo-MianBan');
  const YouMianBan = document.getElementById('You-MianBan');

  // 新外壳：顶部栏状态
  const DingBuZhuangTai = document.getElementById('DingBu-ZhuangTai');
  const CeLanBanBenHao = document.getElementById('CeLan-BanBen-Hao');

  let AnZhuangLuJing = null;
  let DangQianFenZhi = 'LTS';
  let MuLuLieBiao = [];
  let CaoZuoJinXingZhong = false;

  // =============================================
  // 通用小工具
  // =============================================

  function FenZhiMingCheng(fenZhi) {
    if (fenZhi === 'test') return '尝鲜版';
    if (fenZhi === 'main') return '正式版';
    if (fenZhi === 'LTS') return '长期支持版';
    if (fenZhi === 'local') return '本地导入';
    return fenZhi || '-';
  }

  function LuJingMingCheng(luJing) {
    if (!luJing) return '';
    const trimmed = String(luJing).replace(/[\\/]+$/, '');
    const parts = trimmed.split(/[\\/]/).filter(Boolean);
    const last = parts[parts.length - 1];
    return last && !/^[a-zA-Z]:$/.test(last) ? last : luJing;
  }

  function ShiFouLocal() {
    return DangQianFenZhi === 'local';
  }

  function GengXinBiaoQian() {
    const label = FenZhiMingCheng(DangQianFenZhi);
    if (DingBuZhuangTai) {
      DingBuZhuangTai.textContent = AnZhuangLuJing ? (LuJingMingCheng(AnZhuangLuJing) + ' · ' + label) : '未设置安装目录';
    }
    if (DangQianTongDaoBiaoQian) DangQianTongDaoBiaoQian.textContent = label;
    if (AaTouBuZhuangTai) AaTouBuZhuangTai.textContent = label;
    if (YuanChengFenZhiBiaoQian) {
      YuanChengFenZhiBiaoQian.textContent = ShiFouLocal() ? '未检查' : FenZhiMingCheng(DangQianFenZhi);
    }
    if (DangQianLuJingEl) {
      DangQianLuJingEl.textContent = AnZhuangLuJing ? AnZhuangLuJing : '未设置安装目录';
      DangQianLuJingEl.title = AnZhuangLuJing || '';
    }
  }

  function SheZhiCaoZuoDisabled(disabled) {
    CaoZuoJinXingZhong = !!disabled;
    if (AnNiuTianJiaMuLu) AnNiuTianJiaMuLu.disabled = !!disabled;
    if (AnNiuGengHuanLuJing) AnNiuGengHuanLuJing.disabled = !!disabled;
    if (CeLanMuLu) CeLanMuLu.classList.toggle('JinZhi', !!disabled);
  }

  // =============================================
  // 多版本：安装目录列表
  // =============================================

  async function JiazaiMuLuLieBiao() {
    let list = [];
    try {
      if (window.electronAPI.folder.getInstallDirs) {
        list = (await window.electronAPI.folder.getInstallDirs()) || [];
      } else {
        // 兼容旧桥：只有单个安装目录
        const dir = await window.electronAPI.folder.getInstallDir();
        if (dir) {
          const branch = await window.electronAPI.update.getBranch();
          list = [{
            path: dir,
            name: LuJingMingCheng(dir),
            branch: branch || 'LTS',
            active: true,
            exists: true,
            version: null
          }];
        }
      }
    } catch (e) {
      console.error('加载安装目录列表失败:', e);
    }
    MuLuLieBiao = Array.isArray(list) ? list : [];
    const active = MuLuLieBiao.find((m) => m.active);
    if (active) {
      AnZhuangLuJing = active.path;
    } else if (!AnZhuangLuJing) {
      AnZhuangLuJing = null;
    }
    XuanRanMuLuLieBiao();
    GengXinAnZhuangLuJingXianShi();
  }

  function XuanRanMuLuLieBiao() {
    if (!CeLanMuLu) return;
    CeLanMuLu.innerHTML = '';
    const hasList = MuLuLieBiao.length > 0;
    if (CeLanMuLuKong) CeLanMuLuKong.classList.toggle('YinCang', hasList);

    MuLuLieBiao.forEach((item) => {
      const wrap = document.createElement('div');
      wrap.className = 'side-dir-item' + (item.active ? ' JiHuo' : '') + (item.exists === false ? ' QueShi' : '');
      wrap.title = item.path;

      const main = document.createElement('button');
      main.type = 'button';
      main.className = 'side-dir';
      main.setAttribute('role', 'tab');
      main.setAttribute('aria-selected', item.active ? 'true' : 'false');

      const name = document.createElement('span');
      name.className = 'side-dir-name';
      name.textContent = item.name || LuJingMingCheng(item.path);

      const info = document.createElement('span');
      info.className = 'side-dir-meta';
      const verText = item.version ? 'v' + item.version : (item.exists === false ? '目录不存在' : '未检测到版本');
      info.textContent = verText + ' · ' + FenZhiMingCheng(item.branch || 'LTS');

      main.appendChild(name);
      main.appendChild(info);
      main.addEventListener('click', () => {
        if (CaoZuoJinXingZhong || item.active) return;
        QieHuanAnZhuangMuLu(item.path);
      });

      const remove = document.createElement('button');
      remove.type = 'button';
      remove.className = 'side-dir-remove';
      remove.title = '从列表移除（不删除文件）';
      remove.setAttribute('aria-label', '移除 ' + (item.name || item.path));
      remove.innerHTML = '<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/></svg>';
      remove.addEventListener('click', (e) => {
        e.stopPropagation();
        YiChuAnZhuangMuLu(item.path);
      });

      wrap.appendChild(main);
      wrap.appendChild(remove);
      CeLanMuLu.appendChild(wrap);
    });
  }

  /**
   * 初始化安装目录：把已保存的安装目录同步到闭包变量与 UI
   * @param {string|null} luJing - 主进程读取到的已保存安装目录
   */
  function ChuShiHuaAnZhuangLuJing(luJing) {
    AnZhuangLuJing = luJing || null;
    GengXinAnZhuangLuJingXianShi();
    JiazaiMuLuLieBiao();
  }

  function GengXinAnZhuangLuJingXianShi() {
    if (AnZhuangLuJingXianShi) {
      if (AnZhuangLuJing) {
        AnZhuangLuJingXianShi.textContent = AnZhuangLuJing;
        AnZhuangLuJingXianShi.title = AnZhuangLuJing;
      } else {
        AnZhuangLuJingXianShi.textContent = '未设置';
        AnZhuangLuJingXianShi.title = '';
      }
    }
    GengXinBiaoQian();
    GengXinAnNiuZhuangTaiDangQianLuJing();
  }

  /**
   * 根据当前目录结构更新主按钮文字
   * 空目录/不完整 → "安装"，有效目录 → "检查更新"
   */
  async function GengXinAnNiuZhuangTaiDangQianLuJing() {
    if (!AnZhuangLuJing) {
      AnNiuJianChaGengXin.textContent = '请先添加安装目录';
      return;
    }
    if (ShiFouLocal()) {
      AnNiuJianChaGengXin.textContent = '导入';
      return;
    }
    try {
      const jieGou = await window.electronAPI.folder.checkStructure(AnZhuangLuJing);
      if (jieGou === 'empty' || jieGou === 'incomplete') {
        AnNiuJianChaGengXin.textContent = '安装';
      } else if (jieGou === 'not-ooointerface') {
        AnNiuJianChaGengXin.textContent = '检查更新';
      } else {
        AnNiuJianChaGengXin.textContent = '检查更新';
      }
    } catch {
      // 忽略错误，保持当前文字
    }
  }

  /** 刷新当前激活目录的本地版本显示 */
  async function ShuXinDangQianBanBen() {
    if (!AnZhuangLuJing) {
      DangQianBanBen.textContent = '-';
      GengXinBiaoQian();
      return;
    }
    try {
      const ver = await window.electronAPI.update.getLocalVersion(AnZhuangLuJing);
      DangQianBanBen.textContent = ver || '未找到本地版本';
    } catch (e) {
      DangQianBanBen.textContent = '检测失败';
    }
    GengXinBiaoQian();
  }

  /** 切换当前受管理的安装目录（同时恢复该目录的分支），不触碰启动/快捷键设置 */
  async function QieHuanAnZhuangMuLu(luJing) {
    if (CaoZuoJinXingZhong || !luJing || luJing === AnZhuangLuJing) return;
    SheZhiCaoZuoDisabled(true);
    try {
      let branch = null;
      if (window.electronAPI.folder.switchInstallDir) {
        branch = await window.electronAPI.folder.switchInstallDir(luJing);
      } else {
        await window.electronAPI.folder.setInstallDir(luJing);
      }
      AnZhuangLuJing = luJing;
      DangQianFenZhi = branch || (await window.electronAPI.update.getBranch()) || 'LTS';
      AnNiuGengXin.classList.add('YinCang');
      YuanChengBanBen.textContent = '-';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '等待检查';

      await JiazaiMuLuLieBiao();
      GengXinTongDaoAnNiu();
      await ShuXinDangQianBanBen();

      if (ShiFouLocal()) {
        GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
      } else {
        GengXinZhuangTaiWenBen.textContent = '已切换安装目录，正在检查更新...';
        await JianChaGengXin();
      }
    } catch (e) {
      GengXinZhuangTaiWenBen.textContent = '切换安装目录失败: ' + (e.message || e);
    } finally {
      SheZhiCaoZuoDisabled(false);
      GengXinAnNiuZhuangTaiDangQianLuJing();
    }
  }

  async function YiChuAnZhuangMuLu(luJing) {
    if (CaoZuoJinXingZhong) return;
    const item = MuLuLieBiao.find((m) => m.path === luJing);
    const ming = (item && item.name) || LuJingMingCheng(luJing);
    const confirmed = await DialogManager.QueRen(
      '移除安装目录',
      `确定要从管理列表中移除「${ming}」吗？\n\n仅移除记录，不会删除磁盘上的任何文件。`
    );
    if (!confirmed) return;

    SheZhiCaoZuoDisabled(true);
    try {
      let nextActive = null;
      if (window.electronAPI.folder.removeInstallDir) {
        nextActive = await window.electronAPI.folder.removeInstallDir(luJing);
      }
      const wasActive = luJing === AnZhuangLuJing;
      AnZhuangLuJing = nextActive || null;
      await JiazaiMuLuLieBiao();
      if (wasActive) {
        DangQianFenZhi = (await window.electronAPI.update.getBranch()) || 'LTS';
        GengXinTongDaoAnNiu();
        AnNiuGengXin.classList.add('YinCang');
        YuanChengBanBen.textContent = '-';
        if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '等待检查';
        await ShuXinDangQianBanBen();
        if (!AnZhuangLuJing) {
          GengXinZhuangTaiWenBen.textContent = '请先添加安装目录';
        } else if (ShiFouLocal()) {
          GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
        } else {
          await JianChaGengXin();
        }
      }
    } catch (e) {
      GengXinZhuangTaiWenBen.textContent = '移除安装目录失败: ' + (e.message || e);
    } finally {
      SheZhiCaoZuoDisabled(false);
      GengXinAnNiuZhuangTaiDangQianLuJing();
    }
  }

  // =============================================
  // 检查更新 / 安装 / 更新
  // =============================================

  async function JianChaGengXin() {
    try {
      if (!AnZhuangLuJing) {
        AnZhuangLuJing = await window.electronAPI.folder.getInstallDir();
        GengXinAnZhuangLuJingXianShi();
        if (!AnZhuangLuJing) {
          GengXinZhuangTaiWenBen.textContent = '请先设置安装目录';
          return;
        }
      }

      AnNiuJianChaGengXin.disabled = true;
      DangQianBanBen.textContent = '检测中...';
      GengXinZhuangTaiWenBen.textContent = '正在检查更新...';

      // 本地版本检查不需要超时
      const BenDiBanBen = await window.electronAPI.update.getLocalVersion(AnZhuangLuJing);
      DangQianBanBen.textContent = BenDiBanBen || '未找到本地版本';

      // 恢复当前分支并刷新按钮
      DangQianFenZhi = await window.electronAPI.update.getBranch();
      GengXinTongDaoAnNiu();

      // 如果当前是本地模式，不查远程版本
      if (ShiFouLocal()) {
        GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
        if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '本地导入模式不检查远程版本';
        AnNiuGengXin.classList.add('YinCang');
        return;
      }

      GengXinZhuangTaiWenBen.textContent = '正在连接 GitHub...';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '正在获取远程版本...';

      let YuanChengBanBenZhi = null;

      try {
        const timeoutPromise = new Promise((_, reject) =>
          setTimeout(() => reject(new Error('获取远程版本超时')), 5000)
        );
        YuanChengBanBenZhi = await Promise.race([
          window.electronAPI.update.getRemoteVersion(DangQianFenZhi),
          timeoutPromise
        ]);
        YuanChengBanBen.textContent = YuanChengBanBenZhi || '未找到远程版本';
      } catch (remoteError) {
        console.error('获取远程版本失败:', remoteError);
        YuanChengBanBen.textContent = '获取失败';
        if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '无法连接远程仓库';
      }

      if (BenDiBanBen && YuanChengBanBenZhi) {
        const comparison = await window.electronAPI.update.compareVersions(BenDiBanBen, YuanChengBanBenZhi);

        if (comparison > 0) {
          GengXinZhuangTaiWenBen.textContent = '当前版本高于正式版，是否加入尝鲜版？';
          if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '当前版本较新';
          AnNiuGengXin.classList.remove('YinCang');
          AnNiuGengXin.textContent = '加入尝鲜版';
        } else if (comparison < 0) {
          GengXinZhuangTaiWenBen.textContent = '检测到新版本，是否立即更新？';
          if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '发现可用更新';
          AnNiuGengXin.classList.remove('YinCang');
          AnNiuGengXin.textContent = '立即更新';
        } else {
          GengXinZhuangTaiWenBen.textContent = '当前已是最新版本';
          if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '已是最新';
          AnNiuGengXin.classList.add('YinCang');
        }
      } else {
        if (!BenDiBanBen) {
          GengXinZhuangTaiWenBen.textContent = '未检测到本地版本，请先安装';
          if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = YuanChengBanBenZhi ? '可安装' : '获取失败';
        } else if (!YuanChengBanBenZhi) {
          GengXinZhuangTaiWenBen.textContent = '无法获取远程版本，请检查网络';
          if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '获取失败';
        } else {
          GengXinZhuangTaiWenBen.textContent = '版本检测完成';
        }
        AnNiuGengXin.classList.add('YinCang');
      }
    } catch (error) {
      console.error('检查更新失败:', error);
      const errorMessage = error.message || '';
      if (errorMessage.includes('代理连接超时')) {
        GengXinZhuangTaiWenBen.textContent = '代理连接超时，请检查代理是否正常运行';
      } else if (errorMessage.includes('代理 TLS')) {
        GengXinZhuangTaiWenBen.textContent = '代理 TLS 握手失败，请检查代理类型';
      } else if (errorMessage.includes('代理连接错误')) {
        GengXinZhuangTaiWenBen.textContent = '代理连接失败，请检查代理地址和端口';
      } else if (errorMessage.includes('代理服务器关闭')) {
        GengXinZhuangTaiWenBen.textContent = '代理关闭了连接，请检查代理设置';
      } else if (errorMessage.includes('代理连接失败') || errorMessage.includes('proxy') || errorMessage.includes('代理')) {
        GengXinZhuangTaiWenBen.textContent = '代理连接失败，请检查代理设置';
      } else if (errorMessage.includes('timeout') || errorMessage.includes('超时') || errorMessage.includes('ETIMEDOUT')) {
        GengXinZhuangTaiWenBen.textContent = '网络超时，请重试或检查网络连接';
      } else if (errorMessage.includes('ECONNREFUSED')) {
        GengXinZhuangTaiWenBen.textContent = '连接被拒绝，请检查网络代理设置';
      } else if (errorMessage.includes('ECONNRESET')) {
        GengXinZhuangTaiWenBen.textContent = '网络连接被重置，请重试';
      } else if (errorMessage.includes('ENOTFOUND') || errorMessage.includes('getaddrinfo')) {
        GengXinZhuangTaiWenBen.textContent = '无法解析域名，请检查网络连接';
      } else if (errorMessage.includes('HTTP 403')) {
        GengXinZhuangTaiWenBen.textContent = 'GitHub API 访问受限，请稍后重试';
      } else if (errorMessage.includes('HTTP 404')) {
        GengXinZhuangTaiWenBen.textContent = '资源未找到，请检查分支设置';
      } else if (errorMessage.includes('HTTP 5')) {
        GengXinZhuangTaiWenBen.textContent = 'GitHub 服务器错误，请稍后重试';
      } else if (errorMessage.includes('SSL') || errorMessage.includes('TLS') || errorMessage.includes('certificate')) {
        GengXinZhuangTaiWenBen.textContent = 'SSL 连接错误，请检查网络环境';
      } else {
        GengXinZhuangTaiWenBen.textContent = '检查更新失败: ' + error.message;
      }
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '检查失败';
      AnNiuGengXin.classList.add('YinCang');
    } finally {
      AnNiuJianChaGengXin.disabled = false;
      GengXinBiaoQian();
    }
  }

  async function KaiShiShouCiAnZhuang(muBiaoLuJing) {
    try {
      GengXinZhuangTaiWenBen.textContent = '正在首次安装...';
      AnNiuJianChaGengXin.disabled = true;
      SheZhiCaoZuoDisabled(true);

      await ProgressManager.start(() => window.electronAPI.update.firstInstall(muBiaoLuJing));

      GengXinZhuangTaiWenBen.textContent = '安装完成，正在加载...';

      setTimeout(async () => {
        SheZhiCaoZuoDisabled(false);
        await JiazaiMuLuLieBiao();
        JianChaGengXin();
      }, 1500);
    } catch (error) {
      GengXinZhuangTaiWenBen.textContent = '安装失败: ' + error.message;
      AnNiuJianChaGengXin.disabled = false;
      SheZhiCaoZuoDisabled(false);
    }
  }

  async function KaiShiQiangZhiFuGai(muBiaoLuJing) {
    try {
      GengXinZhuangTaiWenBen.textContent = '正在覆盖安装...';
      AnNiuJianChaGengXin.disabled = true;
      SheZhiCaoZuoDisabled(true);

      await ProgressManager.start(() => window.electronAPI.update.forceOverwrite(muBiaoLuJing, DangQianFenZhi));

      GengXinZhuangTaiWenBen.textContent = '覆盖安装完成，正在加载...';

      setTimeout(async () => {
        SheZhiCaoZuoDisabled(false);
        await JiazaiMuLuLieBiao();
        JianChaGengXin();
      }, 1500);
    } catch (error) {
      GengXinZhuangTaiWenBen.textContent = '覆盖安装失败: ' + error.message;
      AnNiuJianChaGengXin.disabled = false;
      SheZhiCaoZuoDisabled(false);
    }
  }

  async function ZhiXingGengXin() {
    if (!AnZhuangLuJing || ShiFouLocal()) return;

    try {
      const BenDiBanBen = await window.electronAPI.update.getLocalVersion(AnZhuangLuJing);
      const YuanChengBanBenZhi = await window.electronAPI.update.getRemoteVersion(DangQianFenZhi);

      if (!YuanChengBanBenZhi) {
        GengXinZhuangTaiWenBen.textContent = '无法获取远程版本，请检查网络';
        return;
      }

      const comparison = await window.electronAPI.update.compareVersions(BenDiBanBen, YuanChengBanBenZhi);

      if (comparison > 0) {
        if (DangQianFenZhi === 'test') {
          GengXinZhuangTaiWenBen.textContent = '当前已是最新尝鲜版本';
          AnNiuGengXin.classList.add('YinCang');
          return;
        }
        const switchToTest = await DialogManager.QueRen('加入尝鲜版', '是否切换到尝鲜版通道？');
        if (switchToTest) {
          await window.electronAPI.update.setBranch('test');
          DangQianFenZhi = 'test';
          GengXinTongDaoAnNiu();

          await window.electronAPI.update.switchBranch(AnZhuangLuJing, 'test');

          await DialogManager.TiShi('切换成功', '已成功切换到尝鲜版通道');
          JiazaiMuLuLieBiao();
          JianChaGengXin();
          return;
        }
        return;
      }

      if (comparison < 0) {
        const shouldUpdate = await DialogManager.QueRen('确认更新', '检测到新版本，是否立即更新？');
        if (!shouldUpdate) return;
      } else {
        GengXinZhuangTaiWenBen.textContent = '当前已是最新版本';
        return;
      }

      GengXinZhuangTaiWenBen.textContent = '正在更新...';
      AnNiuJianChaGengXin.disabled = true;
      AnNiuGengXin.classList.add('YinCang');
      SheZhiCaoZuoDisabled(true);

      await ProgressManager.start(() => window.electronAPI.update.updateApp(AnZhuangLuJing, DangQianFenZhi));

      GengXinZhuangTaiWenBen.textContent = '更新完成，正在重新检测...';

      setTimeout(async () => {
        SheZhiCaoZuoDisabled(false);
        await JiazaiMuLuLieBiao();
        JianChaGengXin();
      }, 1500);
    } catch (error) {
      GengXinZhuangTaiWenBen.textContent = '更新失败: ' + error.message;
      AnNiuJianChaGengXin.disabled = false;
      SheZhiCaoZuoDisabled(false);
    }
  }

  // =============================================
  // 添加 / 切换安装目录
  // =============================================

  async function ChuLiGengHuanLuJing() {
    try {
      await DialogManager.TiShi('添加安装目录', '请选择 OOOInterface 的安装目录，可添加多个目录管理不同版本。');
      const luJing = await window.electronAPI.dialog.selectFolder();

      if (!luJing) return;

      const hasPermission = await window.electronAPI.folder.hasWritePermission(luJing);

      if (!hasPermission) {
        const userPaths = await window.electronAPI.folder.getUserPaths();

        const keNengLuJing = [
          { path: window.electronAPI.path.join(userPaths.desktop, 'OOOInterface'), name: '桌面' },
          { path: window.electronAPI.path.join(userPaths.documents, 'OOOInterface'), name: '文档' },
          { path: window.electronAPI.path.join(userPaths.home, 'OOOInterface'), name: '用户目录' }
        ];

        let tuiJianLuJing = null;
        for (const l of keNengLuJing) {
          const hasPerm = await window.electronAPI.folder.hasWritePermission(l.path);
          if (hasPerm) {
            tuiJianLuJing = l;
            break;
          }
        }

        if (tuiJianLuJing) {
          const shiYongTuiJian = await DialogManager.QueRen(
            '权限不足',
            `没有对该目录的写入权限！\n\n推荐您使用 ${tuiJianLuJing.name} 目录：\n${tuiJianLuJing.path}\n\n是否使用推荐路径？`,
            { QueRenWenBen: '使用推荐路径', QuXiaoWenBen: '继续选择' }
          );

          if (shiYongTuiJian) {
            await window.electronAPI.folder.ensureDirectory(tuiJianLuJing.path);
            await GengHuanLuJingDaiLuJing(tuiJianLuJing.path);
            return;
          }
          return;
        } else {
          await DialogManager.TiShi(
            '权限错误',
            '没有对该目录的写入权限！\n\n建议选择：\n- 桌面\n- 文档\n- 用户目录\n\n或者以管理员身份运行程序。'
          );
          return;
        }
      }

      await GengHuanLuJingDaiLuJing(luJing);
    } catch (error) {
      await DialogManager.TiShi('错误', '添加目录时发生错误: ' + error.message);
    }
  }

  async function ChuLiKongMuLu(luJing) {
    const xuanZe = await DialogManager.XuanZhe(
      '空目录',
      '新目录是空的，请选择操作方式：',
      ['从远程拉取', '从本地导入', '取消']
    );

    if (xuanZe === 0) {
      await window.electronAPI.folder.setInstallDir(luJing);
      AnZhuangLuJing = luJing;
      await JiazaiMuLuLieBiao();
      GengXinAnZhuangLuJingXianShi();
      if (ShiFouLocal()) {
        DangQianFenZhi = 'LTS';
        await window.electronAPI.update.setBranch('LTS');
        GengXinTongDaoAnNiu();
      }
      await JiazaiMuLuLieBiao();
      KaiShiShouCiAnZhuang(luJing);
    } else if (xuanZe === 1) {
      await DialogManager.TiShi('导入 ZIP 文件', '请选择需要导入的 ZIP 压缩包。');
      const zipLuJing = await window.electronAPI.dialog.selectZipFile();
      if (!zipLuJing) return;
      await window.electronAPI.folder.setInstallDir(luJing);
      AnZhuangLuJing = luJing;
      await JiazaiMuLuLieBiao();
      GengXinAnZhuangLuJingXianShi();
      if (!ShiFouLocal()) {
        DangQianFenZhi = 'local';
        await window.electronAPI.update.setBranch('local');
        GengXinTongDaoAnNiu();
      }
      await JiazaiMuLuLieBiao();
      await ChuLiBenDiDaoRu(zipLuJing);
    }
  }

  async function GengHuanLuJingDaiLuJing(luJing) {
    try {
      const structure = await window.electronAPI.folder.checkStructure(luJing);

      if (structure === 'empty') {
        await ChuLiKongMuLu(luJing);
      } else if (structure === 'not-ooointerface') {
        await DialogManager.TiShi('选择错误', '请选择空目录或已包含 OOOInterface 的目录');
      } else if (structure === 'incomplete') {
        const shouldOverwrite = await DialogManager.QueRen('文件不完整', '检测到 OOOInterface 文件不完整，是否重新下载覆盖？');
        if (shouldOverwrite) {
          // 本地模式下"重新下载覆盖"需要远程分支；重置为 LTS，避免 forceOverwrite 使用 local 分支下载错误内容
          if (ShiFouLocal()) {
            DangQianFenZhi = 'LTS';
            await window.electronAPI.update.setBranch('LTS');
            GengXinTongDaoAnNiu();
          }
          await window.electronAPI.folder.setInstallDir(luJing);
          AnZhuangLuJing = luJing;
          DangQianFenZhi = (await window.electronAPI.update.getBranch()) || DangQianFenZhi;
          await JiazaiMuLuLieBiao();
          GengXinAnZhuangLuJingXianShi();
          GengXinTongDaoAnNiu();
          KaiShiQiangZhiFuGai(luJing);
        }
      } else if (structure === 'valid') {
        const confirm = await DialogManager.QueRen('添加安装目录', '确认要添加并切换到该安装目录吗？');
        if (confirm) {
          await window.electronAPI.folder.setInstallDir(luJing);
          AnZhuangLuJing = luJing;
          DangQianFenZhi = (await window.electronAPI.update.getBranch()) || 'LTS';
          await JiazaiMuLuLieBiao();
          GengXinAnZhuangLuJingXianShi();
          GengXinTongDaoAnNiu();
          await DialogManager.TiShi('成功', '安装目录已添加并切换！');
          JianChaGengXin();
        }
      }
    } catch (error) {
      await DialogManager.TiShi('错误', '添加目录时发生错误: ' + error.message);
    }
  }

  // =============================================
  // 通道 / 分支切换
  // =============================================

  function GengXinTongDaoAnNiu() {
    const shiLocal = ShiFouLocal();

    // 顶层通道按钮
    AnNiuYuanCheng.classList.toggle('JiHuo', !shiLocal);
    AnNiuBenDi.classList.toggle('JiHuo', shiLocal);

    // 远程子分支按钮容器
    if (YuanChengFenZhiHang) {
      YuanChengFenZhiHang.classList.toggle('YinCang', shiLocal);
    }

    // 远程版本卡片在本地模式仍并列显示，用文案说明
    if (YuanChengBanBenHang) {
      YuanChengBanBenHang.classList.toggle('BenDi-MoShi', shiLocal);
    }

    // 子分支按钮高亮
    if (AnNiuChangQiZhiChiBan && AnNiuZhengShiBan && AnNiuChangXianBan) {
      AnNiuChangQiZhiChiBan.classList.toggle('JiHuo', DangQianFenZhi === 'LTS');
      AnNiuZhengShiBan.classList.toggle('JiHuo', DangQianFenZhi === 'main');
      AnNiuChangXianBan.classList.toggle('JiHuo', DangQianFenZhi === 'test');
    }

    GengXinAnNiuZhuWenBen();
    GengXinBiaoQian();
  }

  function GengXinAnNiuZhuWenBen() {
    if (ShiFouLocal()) {
      AnNiuJianChaGengXin.textContent = '导入';
      AnNiuGengXin.classList.add('YinCang');
    } else if (AnZhuangLuJing) {
      GengXinAnNiuZhuangTaiDangQianLuJing();
    }
  }

  async function QieHuanFenZhi(fenZhi) {
    // 切换远程子分支
    if (fenZhi === 'LTS' || fenZhi === 'main' || fenZhi === 'test') {
      if (ShiFouLocal()) {
        await DialogManager.TiShi('提示', '当前是本地模式，请先切换到远程模式');
        return;
      }

      if (fenZhi === DangQianFenZhi) {
        await DialogManager.TiShi('提示', `当前已经是${FenZhiMingCheng(fenZhi)}通道`);
        return;
      }

      if (!AnZhuangLuJing) {
        await DialogManager.TiShi('提示', '请先添加安装目录');
        return;
      }

      const fenZhiMingCheng = FenZhiMingCheng(fenZhi);
      const confirmed = await DialogManager.QueRen('切换分支', `确定要切换到${fenZhiMingCheng}吗？将下载对应分支的文件并覆盖当前安装目录。`);
      if (!confirmed) return;

      try {
        AnNiuJianChaGengXin.disabled = true;
        SheZhiCaoZuoDisabled(true);
        GengXinZhuangTaiWenBen.textContent = `正在切换到${fenZhiMingCheng}...`;

        await window.electronAPI.update.setBranch(fenZhi);
        DangQianFenZhi = fenZhi;
        GengXinTongDaoAnNiu();

        await ProgressManager.start(() => window.electronAPI.update.switchBranch(AnZhuangLuJing, fenZhi));

        await DialogManager.TiShi('切换成功', `已切换到${fenZhiMingCheng}通道`);
        await JiazaiMuLuLieBiao();
        JianChaGengXin();
      } catch (error) {
        console.error('切换分支失败:', error);
        GengXinZhuangTaiWenBen.textContent = '切换失败: ' + error.message;
        AnNiuJianChaGengXin.disabled = false;
      } finally {
        SheZhiCaoZuoDisabled(false);
      }
      return;
    }

    // 切换顶层通道（远程 / 本地）
    if (fenZhi === 'remote') {
      if (!ShiFouLocal()) {
        await DialogManager.TiShi('提示', '当前已是远程模式');
        return;
      }

      // 先让用户看到"远程"按钮高亮、子分支行出现
      DangQianFenZhi = 'LTS';
      GengXinTongDaoAnNiu();
      GengXinZhuangTaiWenBen.textContent = '正在检测远程版本...';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '正在检测远程版本...';

      if (!AnZhuangLuJing) {
        await window.electronAPI.update.setBranch('LTS');
        return;
      }

      let jianCeQuXiao = false;
      let jianCeWanCheng = false;
      let BenDiBanBen = null;
      let YuanChengLTS = null;
      let YuanChengMain = null;

      const jianCeZheZhao = document.createElement('div');
      jianCeZheZhao.className = 'overlay detect-overlay';
      jianCeZheZhao.innerHTML = `
        <div class="JianCe-DuiHua">
          <div class="dialog-head">
            <div class="dialog-title">检测远程版本</div>
          </div>
          <div class="dialog-body">
            <p class="dialog-message" id="jianCe-zhuangTai">正在检测远程版本号...</p>
          </div>
          <div class="dialog-actions">
            <button class="btn btn-secondary" id="jianCe-quxiao">取消</button>
          </div>
        </div>
      `;
      document.body.appendChild(jianCeZheZhao);
      requestAnimationFrame(() => jianCeZheZhao.classList.add('JiHuo'));

      const quXiaoJianCe = () => {
        if (jianCeQuXiao || jianCeWanCheng) return;
        jianCeQuXiao = true;
        document.removeEventListener('keydown', jianCeEscHandler);
        jianCeZheZhao.classList.remove('JiHuo');
        setTimeout(() => {
          if (jianCeZheZhao.parentNode) document.body.removeChild(jianCeZheZhao);
        }, 350);
        DangQianFenZhi = 'local';
        window.electronAPI.update.setBranch('local');
        GengXinTongDaoAnNiu();
        GengXinZhuangTaiWenBen.textContent = '已切换回本地模式';
        AnNiuGengXin.classList.add('YinCang');
      };

      jianCeZheZhao.addEventListener('click', (e) => {
        if (e.target === jianCeZheZhao) quXiaoJianCe();
      });
      document.getElementById('jianCe-quxiao').addEventListener('click', quXiaoJianCe);
      const jianCeEscHandler = (e) => {
        if (e.key === 'Escape' && !jianCeQuXiao) quXiaoJianCe();
      };
      document.addEventListener('keydown', jianCeEscHandler);

      const taiEl = document.getElementById('jianCe-zhuangTai');

      try {
        taiEl.textContent = '正在获取本地版本号...';
        BenDiBanBen = await window.electronAPI.update.getLocalVersion(AnZhuangLuJing);
        if (jianCeQuXiao) return;

        taiEl.textContent = '正在获取长期支持版版本号...';
        YuanChengLTS = await window.electronAPI.update.getRemoteVersion('LTS');
        if (jianCeQuXiao) return;

        taiEl.textContent = '正在获取正式版版本号...';
        YuanChengMain = await window.electronAPI.update.getRemoteVersion('main');
        if (jianCeQuXiao) return;
      } catch (e) {
        console.error('版本检测异常:', e);
      }

      if (jianCeQuXiao) return;

      jianCeWanCheng = true;
      document.removeEventListener('keydown', jianCeEscHandler);
      jianCeZheZhao.classList.remove('JiHuo');
      setTimeout(() => {
        if (jianCeZheZhao.parentNode) document.body.removeChild(jianCeZheZhao);
      }, 350);

      // 智能选择最接近本地版本的远程分支
      let shiJiFenZhi = null;

      if (!BenDiBanBen) {
        await DialogManager.TiShi('版本检测失败', '无法读取本地版本号，请手动选择要切换的远程分支。');
      } else if (!YuanChengLTS || !YuanChengMain) {
        const queShi = [];
        if (!YuanChengLTS) queShi.push('长期支持版');
        if (!YuanChengMain) queShi.push('正式版');
        await DialogManager.TiShi(
          '远程版本获取失败',
          `无法获取 ${queShi.join('、')} 的远程版本号（可能是网络或代理问题）。\n\n请手动选择要切换的分支。`
        );
      } else {
        const cmpLTS = await window.electronAPI.update.compareVersions(BenDiBanBen, YuanChengLTS);
        const cmpMain = await window.electronAPI.update.compareVersions(BenDiBanBen, YuanChengMain);

        if (cmpMain >= 0) {
          shiJiFenZhi = 'test';
        } else if (cmpLTS >= 0) {
          shiJiFenZhi = 'main';
        } else {
          shiJiFenZhi = 'LTS';
        }
      }

      if (!shiJiFenZhi) {
        const xuanZe = await DialogManager.XuanZhe(
          '手动选择分支',
          '请选择要切换到的远程分支：',
          ['长期支持版', '正式版', '尝鲜版']
        );
        if (xuanZe === 0) {
          shiJiFenZhi = 'LTS';
        } else if (xuanZe === 1) {
          shiJiFenZhi = 'main';
        } else if (xuanZe === 2) {
          shiJiFenZhi = 'test';
        } else {
          DangQianFenZhi = 'local';
          await window.electronAPI.update.setBranch('local');
          GengXinTongDaoAnNiu();
          GengXinZhuangTaiWenBen.textContent = '已切换回本地模式';
          AnNiuGengXin.classList.add('YinCang');
          return;
        }
      }

      DangQianFenZhi = shiJiFenZhi;
      GengXinTongDaoAnNiu();
      GengXinZhuangTaiWenBen.textContent = '远程模式';

      const fenZhiMingCheng = FenZhiMingCheng(shiJiFenZhi);

      const confirmed = await DialogManager.QueRen(
        '切换通道',
        `将切换到 ${fenZhiMingCheng} 并下载远程分支文件覆盖本地。\n\n是否继续？`
      );
      if (!confirmed) return;

      try {
        AnNiuJianChaGengXin.disabled = true;
        SheZhiCaoZuoDisabled(true);
        GengXinZhuangTaiWenBen.textContent = `正在切换到${fenZhiMingCheng}...`;

        await window.electronAPI.update.setBranch(shiJiFenZhi);
        DangQianFenZhi = shiJiFenZhi;
        GengXinTongDaoAnNiu();

        await ProgressManager.start(() => window.electronAPI.update.switchBranch(AnZhuangLuJing, shiJiFenZhi));

        await DialogManager.TiShi('切换成功', `已切换到${fenZhiMingCheng}模式`);
        await JiazaiMuLuLieBiao();
        JianChaGengXin();
      } catch (error) {
        console.error('切换通道失败:', error);
        GengXinZhuangTaiWenBen.textContent = '切换失败: ' + error.message;
        AnNiuJianChaGengXin.disabled = false;
      } finally {
        SheZhiCaoZuoDisabled(false);
      }
      return;
    }

    // 切换到本地模式
    if (fenZhi === 'local') {
      if (ShiFouLocal()) {
        await DialogManager.TiShi('提示', '当前已是本地导入模式');
        return;
      }

      DangQianFenZhi = 'local';
      await window.electronAPI.update.setBranch('local');
      GengXinTongDaoAnNiu();
      await JiazaiMuLuLieBiao();

      GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '本地导入模式不检查远程版本';
      AnNiuGengXin.classList.add('YinCang');

      if (AnZhuangLuJing) {
        await ShuXinDangQianBanBen();
      }
      return;
    }
  }

  // =============================================
  // 本地 ZIP 导入
  // =============================================

  async function ChuLiBenDiDaoRu(zipLuJing) {
    if (!zipLuJing) return;

    if (!AnZhuangLuJing) {
      await DialogManager.TiShi('选择安装目录', '请选择 OOOInterface 的安装目录。');
      const luJing = await window.electronAPI.dialog.selectFolder();
      if (!luJing) return;
      AnZhuangLuJing = luJing;
      await window.electronAPI.folder.setInstallDir(luJing);
      await JiazaiMuLuLieBiao();
      GengXinAnZhuangLuJingXianShi();
    }

    const confirmed = await DialogManager.QueRen(
      '确认导入',
      `确定要从以下 ZIP 文件导入吗？\n\n${zipLuJing}\n\n这将覆盖安装目录中的现有文件。`,
      { QueRenWenBen: '导入', QuXiaoWenBen: '取消' }
    );
    if (!confirmed) return;

    try {
      GengXinZhuangTaiWenBen.textContent = '正在导入...';
      AnNiuJianChaGengXin.disabled = true;
      SheZhiCaoZuoDisabled(true);

      await window.electronAPI.update.importLocalZip(zipLuJing);

      GengXinJinDu.style.transform = 'scaleX(1)';
      GengXinZhuangTaiWenBen.textContent = '导入完成，正在刷新...';

      setTimeout(() => {
        GengXinJinDu.style.transform = 'scaleX(0)';
      }, 300);

      setTimeout(async () => {
        AnNiuJianChaGengXin.disabled = false;
        SheZhiCaoZuoDisabled(false);

        await JiazaiMuLuLieBiao();
        await ShuXinDangQianBanBen();
        GengXinZhuangTaiWenBen.textContent = '导入成功！';
      }, 1500);
    } catch (error) {
      GengXinZhuangTaiWenBen.textContent = '导入失败: ' + error.message;
      AnNiuJianChaGengXin.disabled = false;
      SheZhiCaoZuoDisabled(false);
    }
  }

  function ChuLiTuoZhuaDaoRu(zipLuJing) {
    if (!ShiFouLocal()) {
      DangQianFenZhi = 'local';
      window.electronAPI.update.setBranch('local');
      GengXinTongDaoAnNiu();
      JiazaiMuLuLieBiao();
      GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '本地导入模式不检查远程版本';
      AnNiuGengXin.classList.add('YinCang');
    }
    ChuLiBenDiDaoRu(zipLuJing);
  }

  async function ChuLiAnNiuZhu() {
    if (!AnZhuangLuJing) {
      await DialogManager.TiShi('提示', '请先添加安装目录');
      return;
    }
    if (!ShiFouLocal()) {
      try {
        const jieGou = await window.electronAPI.folder.checkStructure(AnZhuangLuJing);
        if (jieGou === 'empty') {
          KaiShiShouCiAnZhuang(AnZhuangLuJing);
          return;
        }
        if (jieGou === 'incomplete') {
          KaiShiQiangZhiFuGai(AnZhuangLuJing);
          return;
        }
      } catch {
        // 检查失败，继续执行原有的更新检查
      }
      await JianChaGengXin();
      return;
    }

    try {
      await DialogManager.TiShi('导入 ZIP 文件', '请选择需要导入的 ZIP 压缩包。');
      const zipLuJing = await window.electronAPI.dialog.selectZipFile();
      if (zipLuJing) {
        await ChuLiBenDiDaoRu(zipLuJing);
      }
    } catch (error) {
      console.error('选择 ZIP 文件失败:', error);
    }
  }

  // =============================================
  // 事件绑定
  // =============================================

  AnNiuJianChaGengXin.addEventListener('click', ChuLiAnNiuZhu);
  AnNiuGengXin.addEventListener('click', ZhiXingGengXin);
  AnNiuXieZai.addEventListener('click', () => UninstallFlow.start(AnNiuXieZai));

  const AnNiuSheDing = document.getElementById('AnNiu-SheDing');
  const SheDingMianBan = document.getElementById('SheDing-MianBan');
  if (AnNiuSheDing && SheDingMianBan) {
    AnNiuSheDing.addEventListener('click', () => {
      SheDingMianBan.classList.toggle('JiHuo');
    });
  }

  // ESC 优先收起更新面板内嵌的附加开关区（并阻止继续触发隐藏窗口）
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || !SheDingMianBan || !SheDingMianBan.classList.contains('JiHuo')) return;
    const duiHua = document.getElementById('DuiHua-ZheZhao');
    if (duiHua && duiHua.classList.contains('JiHuo')) return;
    const sheZhi = document.getElementById('SheZhi-ZheZhao');
    if (sheZhi && sheZhi.classList.contains('JiHuo')) return;
    SheDingMianBan.classList.remove('JiHuo');
    e.stopImmediatePropagation();
  });

  if (AnNiuTianJiaMuLu) AnNiuTianJiaMuLu.addEventListener('click', ChuLiGengHuanLuJing);
  if (AnNiuGengHuanLuJing) AnNiuGengHuanLuJing.addEventListener('click', ChuLiGengHuanLuJing);

  // 新外壳：左侧栏 / 顶部栏 / 右侧栏快捷入口
  const bangDingDianJi = (id, handler) => {
    const el = document.getElementById(id);
    if (el) el.addEventListener('click', handler);
  };
  const daKaiMuLu = async (method, label) => {
    try {
      await window.electronAPI.app[method]();
    } catch (e) {
      await DialogManager.TiShi('无法打开', (label || '目录') + '打开失败: ' + (e.message || e));
    }
  };
  bangDingDianJi('AnNiu-CeLan-JianCha', ChuLiAnNiuZhu);
  bangDingDianJi('AnNiu-CeLan-DaKai-AnZhuang', () => daKaiMuLu('openInstallDir', '安装目录'));
  bangDingDianJi('AnNiu-CeLan-DaKai-PeiZhi', () => daKaiMuLu('openConfigDir', '配置目录'));
  bangDingDianJi('AnNiu-CeLan-DaKai-RiZhi', () => daKaiMuLu('openLogDir', '日志目录'));
  bangDingDianJi('AnNiu-DingBu-JianCha', ChuLiAnNiuZhu);
  const daKaiSheZhiKuang = () => {
    if (window.SettingsPage && window.SettingsPage.daKaiSheZhi) window.SettingsPage.daKaiSheZhi();
  };
  bangDingDianJi('AnNiu-CeLan-SheZhi', daKaiSheZhiKuang);

  if (CeLanBanBenHao && window.OUA_VERSION && window.OUA_VERSION.version) {
    CeLanBanBenHao.textContent = window.OUA_VERSION.version;
  }

  // 顶层通道切换
  AnNiuYuanCheng.addEventListener('click', () => QieHuanFenZhi('remote'));
  AnNiuBenDi.addEventListener('click', () => QieHuanFenZhi('local'));
  // 远程子分支切换
  AnNiuChangQiZhiChiBan.addEventListener('click', () => QieHuanFenZhi('LTS'));
  AnNiuZhengShiBan.addEventListener('click', () => QieHuanFenZhi('main'));
  AnNiuChangXianBan.addEventListener('click', () => QieHuanFenZhi('test'));

  // =============================================
  // 可隐藏式侧栏（主界面左右面板 + 设置菜单）
  // =============================================

  function ChuShiHuaKeCangCebian() {
    const setup = (panel, button, storageKey) => {
      if (!panel || !button) return;
      let collapsed = false;
      try { collapsed = localStorage.getItem(storageKey) === '1'; } catch (_) {}
      const apply = () => {
        panel.classList.toggle('collapsed', collapsed);
        button.setAttribute('aria-expanded', collapsed ? 'false' : 'true');
        button.title = collapsed ? '展开' : '收起';
        const svg = button.querySelector('svg');
        if (svg) svg.style.transform = collapsed ? 'rotate(180deg)' : '';
      };
      apply();
      button.addEventListener('click', () => {
        collapsed = !collapsed;
        try { localStorage.setItem(storageKey, collapsed ? '1' : '0'); } catch (_) {}
        apply();
      });
    };
    setup(ZuoMianBan, AnNiuZuoCebian, 'oua-sidebar-left-collapsed');
    setup(YouMianBan, AnNiuYouCebian, 'oua-sidebar-right-collapsed');

    // 设置弹窗内左侧菜单可隐藏
    const settingsModal = document.getElementById('SheZhi-ZheZhao');
    const settingsBtn = document.getElementById('SheZhi-Cebian-AnNiu');
    if (settingsModal && settingsBtn) {
      let collapsed = false;
      try { collapsed = localStorage.getItem('oua-settings-sidebar-collapsed') === '1'; } catch (_) {}
      const apply = () => {
        settingsModal.classList.toggle('settings-sidebar-collapsed', collapsed);
        settingsBtn.setAttribute('aria-expanded', collapsed ? 'false' : 'true');
      };
      apply();
      settingsBtn.addEventListener('click', () => {
        collapsed = !collapsed;
        try { localStorage.setItem('oua-settings-sidebar-collapsed', collapsed ? '1' : '0'); } catch (_) {}
        apply();
      });
    }
  }

  // =============================================
  // 更新面板附加开关（最小化到托盘 / 自动更新 / 轻量模式）
  // 仅保存自身字段，合并读取后再写回，不影响「启动与快捷键」里的开机自启动与热键；
  // 切换安装目录也不会重新加载这些开关。
  // =============================================

  async function BaoCunGengXinMianBanKaiGuan(patch) {
    const latest = await window.electronAPI.settings.getStartupConfig();
    const next = Object.assign({
      launchOnBoot: false,
      minimizeToTray: false,
      autoUpdate: false,
      lightweightMode: false
    }, latest || {}, patch || {});
    await window.electronAPI.settings.setStartupConfig({
      launchOnBoot: !!next.launchOnBoot,
      minimizeToTray: !!next.minimizeToTray,
      autoUpdate: !!next.autoUpdate,
      lightweightMode: !!next.lightweightMode
    });
  }

  function GengXinQingLiangMoShiKeJian() {
    if (!QingLiangMoShiLieBiao) return;
    const zhiChiPingTai = !window.electronAPI || window.electronAPI.platform === 'win32' || window.electronAPI.platform === 'linux';
    const tuoPanKaiQi = KaiGuanZuiXiaoHuaTuoPan && KaiGuanZuiXiaoHuaTuoPan.checked;
    QingLiangMoShiLieBiao.classList.toggle('YinCang', !zhiChiPingTai || !tuoPanKaiQi);
  }

  async function JiazaiGengXinMianBanKaiGuan() {
    try {
      const startupConfig = await window.electronAPI.settings.getStartupConfig();
      if (KaiGuanZuiXiaoHuaTuoPan) KaiGuanZuiXiaoHuaTuoPan.checked = !!(startupConfig && startupConfig.minimizeToTray);
      if (KaiGuanZiDongGengXin) KaiGuanZiDongGengXin.checked = !!(startupConfig && startupConfig.autoUpdate);
      if (KaiGuanQingLiangMoShi) KaiGuanQingLiangMoShi.checked = !!(startupConfig && startupConfig.lightweightMode);
      GengXinQingLiangMoShiKeJian();
    } catch (e) {
      console.error('加载更新面板开关失败:', e);
    }
  }

  if (KaiGuanZuiXiaoHuaTuoPan) {
    KaiGuanZuiXiaoHuaTuoPan.addEventListener('change', async () => {
      await BaoCunGengXinMianBanKaiGuan({ minimizeToTray: KaiGuanZuiXiaoHuaTuoPan.checked });
      GengXinQingLiangMoShiKeJian();
    });
  }
  if (KaiGuanZiDongGengXin) {
    KaiGuanZiDongGengXin.addEventListener('change', async () => {
      await BaoCunGengXinMianBanKaiGuan({ autoUpdate: KaiGuanZiDongGengXin.checked });
    });
  }
  if (KaiGuanQingLiangMoShi) {
    KaiGuanQingLiangMoShi.addEventListener('change', async () => {
      const isLightweight = KaiGuanQingLiangMoShi.checked;
      // 开启轻量模式时，自动启用最小化到托盘
      if (isLightweight && KaiGuanZuiXiaoHuaTuoPan) {
        KaiGuanZuiXiaoHuaTuoPan.checked = true;
      }
      await BaoCunGengXinMianBanKaiGuan({
        lightweightMode: isLightweight,
        minimizeToTray: KaiGuanZuiXiaoHuaTuoPan ? KaiGuanZuiXiaoHuaTuoPan.checked : false
      });
    });
  }

  // =============================================
  // 初始化
  // =============================================

  async function Jiazaiqidongshezhi() {
    try {
      // 恢复保存的分支状态
      const savedBranch = await window.electronAPI.update.getBranch();
      DangQianFenZhi = savedBranch || 'LTS';
      GengXinTongDaoAnNiu();

      if (ShiFouLocal()) {
        GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
        if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '本地导入模式不检查远程版本';
        AnNiuGengXin.classList.add('YinCang');
      }

      await JiazaiMuLuLieBiao();
      GengXinAnNiuZhuangTaiDangQianLuJing();
      await JiazaiGengXinMianBanKaiGuan();
    } catch (e) {
      console.error('初始化更新面板失败:', e);
    }
  }

  // 监听托盘「切换分支」完成事件，刷新页面状态
  if (window.electronAPI && window.electronAPI.update && window.electronAPI.update.onBranchSwitched) {
    window.electronAPI.update.onBranchSwitched((branch) => {
      DangQianFenZhi = branch || DangQianFenZhi;
      GengXinTongDaoAnNiu();
      JiazaiMuLuLieBiao();
      JianChaGengXin();
    });
  }

  // 监听配置文件变更（托盘 / CLI 改写 config.json）：只刷新更新面板自身
  if (window.electronAPI && window.electronAPI.settings && window.electronAPI.settings.onConfigUpdated) {
    window.electronAPI.settings.onConfigUpdated(async () => {
      await JiazaiGengXinMianBanKaiGuan();
      await JiazaiMuLuLieBiao();
      const savedBranch = await window.electronAPI.update.getBranch();
      DangQianFenZhi = savedBranch || DangQianFenZhi;
      GengXinTongDaoAnNiu();
      await ShuXinDangQianBanBen();
    });
  }

  async function ChuLiShouCiXuanZe(luJing, moShi) {
    AnZhuangLuJing = luJing;
    await JiazaiMuLuLieBiao();
    GengXinAnZhuangLuJingXianShi();

    if (moShi === 'local') {
      DangQianFenZhi = 'local';
      await window.electronAPI.update.setBranch('local');
      GengXinTongDaoAnNiu();
      await JiazaiMuLuLieBiao();
      GengXinZhuangTaiWenBen.textContent = '本地导入模式：可导入 ZIP 压缩包';
      if (YuanChengZhuangTaiWenBen) YuanChengZhuangTaiWenBen.textContent = '本地导入模式不检查远程版本';
      AnNiuGengXin.classList.add('YinCang');

      await DialogManager.TiShi('导入 ZIP 文件', '请选择需要导入的 ZIP 压缩包。');
      const zipLuJing = await window.electronAPI.dialog.selectZipFile();
      if (zipLuJing) {
        await ChuLiBenDiDaoRu(zipLuJing);
      }
    } else {
      DangQianFenZhi = 'LTS';
      await window.electronAPI.update.setBranch('LTS');
      GengXinTongDaoAnNiu();
      await JiazaiMuLuLieBiao();
      KaiShiShouCiAnZhuang(luJing);
    }
  }

  ChuShiHuaKeCangCebian();
  Jiazaiqidongshezhi();

  window.UpdatePage = {
    JianChaGengXin,
    KaiShiShouCiAnZhuang,
    KaiShiQiangZhiFuGai,
    ChuLiGengHuanLuJing,
    ChuLiTuoZhuaDaoRu,
    ChuLiKongMuLu,
    ChuLiBenDiDaoRu,
    ChuLiShouCiXuanZe,
    ChuShiHuaAnZhuangLuJing,
    JiazaiMuLuLieBiao,
    QieHuanAnZhuangMuLu,
    YiChuAnZhuangMuLu
  };
})();
