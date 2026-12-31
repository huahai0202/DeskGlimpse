<p align="center">
  <img src="docs/banner.svg" width="100%" alt="DeskGlimpse v4.1.0 · Windows 11 原生 Rust 透明桌面组件">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/download/v4.1.0/DeskGlimpse.exe"><img src="docs/download.svg" width="220" alt="下载单文件版 EXE"></a>
  &nbsp;
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/download/v4.1.0/DeskGlimpse-Service-x64.zip"><img src="docs/download-service.svg" width="220" alt="下载含电量服务的完整包 ZIP"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/DeskGlimpse/releases/tag/v4.1.0">v4.1.0 更新说明与校验值</a> &nbsp; · &nbsp; <a href="rust/README.md">安装、迁移与卸载</a> &nbsp; · &nbsp; <a href="rust/src">Rust 源码</a>
</p>

**DeskGlimpse** 是一款 Windows 11 透明桌面组件。看时间和天气、查看耳机与手柄的电量，或者直接在桌面切歌。组件可以拖到任意显示器，打开其他应用时留在窗口后面。

**v4.1.0** 使用 Rust、Win32、Direct2D 和 DirectWrite，无需 WebView2 或 .NET。桌面组件与可选的电量服务共用一个 EXE。桌面始终以普通权限运行，服务由 Windows 单独启动。

## 选择下载

| 下载 | 适合谁 | 如何使用 |
| --- | --- | --- |
| [单文件版 · DeskGlimpse.exe](https://github.com/huahai0202/DeskGlimpse/releases/download/v4.1.0/DeskGlimpse.exe) | 使用时钟、天气、音乐、蓝牙耳机和手柄 DInput 模式 | 双击运行 |
| [完整包 · DeskGlimpse-Service-x64.zip](https://github.com/huahai0202/DeskGlimpse/releases/download/v4.1.0/DeskGlimpse-Service-x64.zip) | 使用黑武士 4 的 XInput 电量服务，或升级已有服务 | 解压后使用随附的安装脚本，详见下文 |

**升级提醒**　先右键退出旧组件。只使用单文件版时直接运行新版即可。已安装电量服务的用户请下载 ZIP 并执行 `Upgrade`。程序沿用当前用户的设置和天气凭据。

## 新版亮点

- **音乐控制**　通过 Windows 媒体会话显示封面、歌名和艺人。点击上一首、播放或暂停、下一首，悬停进度条查看时间，点击或拖动跳转。播放器未开放的操作会变灰。暂停时保留歌曲栏，停止播放后收起。
- **多屏布局**　在「通用」页选择显示器和四角位置，或拖动组件自由摆放。支持边缘吸附、锁定位置和断屏回退。
- **设备电量**　在「模块」页分别设置耳机和手柄的显示名称，留空恢复默认值。设备连接时图标渐亮，充电时电量条显示流光。短暂读取失败时保留最近的有效值。
- **动态帧率**　天气动画保留 120 帧，接电时默认 20 FPS，电池供电时 10 FPS，节能模式 5 FPS。桌面被遮挡后暂停绘制，约 5 秒后释放绘图缓存。
- **显示修复**　修复设置窗口最大化时反复缩放的问题，减少打开时的颜色闪烁。切歌时优先更新时长和进度，封面随后加载。

## 快速上手

1. 启动主程序，按 <kbd>Win</kbd> + <kbd>D</kbd> 查看桌面。双击组件可手动刷新，右键可打开设置或退出。
2. 在 **设置 → 模块** 中选择要显示的内容。在 **外观** 中调整字体、明暗、缩放、设备顺序和间距，桌面会同步预览。
3. 需要天气时，在 **设置 → 天气** 中[配置和风天气](#配置和风天气)。只看时间和设备电量可以离线使用。
4. 点击 **保存** 或按 <kbd>Ctrl</kbd> + <kbd>S</kbd> 应用更改。点击 **取消** 可撤销预览。

<p align="center">
  <img src="docs/rust-settings.png" width="680" alt="Rust 版透明设置窗口，预览时钟、天气、设备与音乐控制">
  <br><sub>原生 Rust 版设置预览，使用模拟数据。</sub>
</p>

## 可选的独立电量服务

黑武士 4 **蓝灯 DInput** 模式可直接通过 HID 读取。**白灯 XInput** 模式的飞智直读需要已安装并运行的[飞智 Xbox 过滤驱动](tools/README.md)。完整包提供电量服务，驱动需另行准备。

退出组件，解压完整包，在解压目录打开管理员 PowerShell。根据安装情况选择一条命令。

```powershell
# 首次安装
.\BatteryService.ps1 Install

# 已安装服务，包括 v4.0.0
.\BatteryService.ps1 Upgrade
```

安装后，以普通权限运行 `%ProgramFiles%\DeskGlimpseNative\DeskGlimpse.exe`。独立服务随系统启动，每约 3 秒查询一次手柄。日常启动主程序无需管理员授权。

**登录时显示组件**　默认安装只设置服务自启。若尚未设置登录任务，按 <kbd>Win</kbd> + <kbd>R</kbd>，输入 `shell:startup`，将主程序快捷方式放入该目录。已有旧版登录任务时，请先阅读[任务迁移和服务移除说明](rust/README.md#可选的白灯电量服务)。

## 配置和风天气

1. 在[和风控制台](https://console.qweather.com/project)创建项目，添加 **API KEY** 类型的凭据。按需启用下表中的接口。可参阅[项目与凭据说明](https://dev.qweather.com/docs/configuration/project-and-key/)。
2. 从[控制台设置](https://console.qweather.com/setting)复制个人 **API Host**，在组件的 **设置 → 天气** 中填写 Host 和 API Key，点击 **测试连接**。
3. 输入城市名或拼音，点击 **搜索** 并选中结果，再点击 **保存**。默认地点是安徽宣州，也可输入 `名称,纬度,经度`，例如 `宣州,30.94658,118.7495`。

| 需要的功能 | 在和风控制台启用 |
| --- | --- |
| 实况、今日高低温、明日降温、逐小时降雨概率 | 天气预报 |
| 两小时雨强图、预计降雨时段 | 分钟降水 |
| 气象台预警与原文 | 天气预警 |
| 搜索国内城市 | GeoAPI |

程序不附带公共密钥。Host 和密钥用 Windows 当前用户的 DPAPI 加密保存在本机。上传截图前请遮住两项凭据。接口用量和费用请查看[和风天气定价](https://dev.qweather.com/docs/finance/pricing/)。

## 天气与提醒

时钟使用电脑本地时间，天气预报使用北京时间。天气图标随昼夜和天气变化。温度条两端是今日最低温和最高温，白点标出当前气温。

| 功能 | 何时显示 | 如何查看或关闭 |
| --- | --- | --- |
| **未来两小时雨强** | 分钟预报有雨时显示 24 根柱子，每根代表 5 分钟 | 柱子越高，雨势越强。蓝色短横线表示无雨，灰色细线表示数据缺失。无雨、仅降雪或预报失效时整张图自动隐藏 |
| **未来三小时降雨提醒** | 逐小时降雨概率达到设定值，默认 60%。有分钟数据时优先显示预计降雨时段 | 点击整条提醒关闭。未关闭的提醒重启后恢复，两次提醒至少间隔 2 小时 |
| **气象预警** | 按级别排列，红色和橙色优先，图标可开启呼吸动画 | 点击预警展开透明详情，再点同一条收起，点击其他预警可切换。超过三条可展开查看全部，解除或到期后自动移除 |
| **明日降温** | 明日最高温比今天低至少 5°C，阈值可调 | 点击关闭当天的降温提醒 |

这些功能可在 **设置 → 天气** 中分别开关。提醒只显示在组件内，不发送系统通知。

<details>
<summary><strong>刷新频率和数据来源</strong></summary>

- 天气数据来自[和风天气](https://www.qweather.com/)。实况默认每 15 分钟刷新，缓存最多保留 45 分钟。高低温和逐小时预报通常每小时刷新。
- 开启雨强图或降雨提醒后，每 5 分钟检查分钟降水。气象预警独立刷新，默认每 5 分钟检查一次。
- 城市搜索使用[和风 GeoAPI](https://dev.qweather.com/docs/api/geoapi/city-lookup/)，天气按选定坐标查询，无需系统定位权限。
- 耳机默认每 15 秒刷新，手柄每 5 秒刷新。桌面组件被遮挡且设置窗口关闭时，主程序暂停轮询设备，独立服务仍按自己的周期读取手柄。

</details>

## 飞智黑武士 4 Pro

**白灯和蓝灯自动识别。** 手柄切换模式后，组件会在下一次刷新时选择对应的读取方式。默认每 5 秒检查一次，也可以双击手柄图标立即刷新，无需重启组件。

| 手柄模式 | 读取方式 | 使用说明 |
| :--- | :--- | :--- |
| 蓝灯 DInput | 直接读取 HID 设备信息 | 无需安装飞智 Xbox 过滤驱动。若只收到充电码，显示「充电中」和「—」。 |
| 白灯 XInput | 优先读取独立服务的近期报告，缺失时尝试驱动直读、Windows 和 XInput | 直读依赖[飞智 Xbox 过滤驱动](tools/README.md)。如果只能读取档位，显示空、低、中或满。 |

**为什么绿灯时从 80% 变成了 100%？** 实测黑武士 4 刺客信条联名款（机型 91）亮绿灯时，两种模式都返回 `04`。组件据此换算这款手柄的满电档位。

| 上报档位 | `01` | `02` | `03` | `04` | `05` |
| :--- | :---: | :---: | :---: | :---: | :---: |
| 估算电量 | 25% | 50% | 75% | 100% | 100% |

**100% 是档位估算值。** 红灯和绿灯都可能上报 `04`。有明确充电报告时显示「充电中」，接电但无法确认充满时显示「已接电」。请以手柄充电指示灯判断是否充满。独立充电时，接电标志无法确定数据是否仍通过 2.4G 接收器传输。

<details>
<summary><strong>为什么显示「已识别」或「—」？</strong></summary>

- **已识别**　检测到接收器或设备接口，但还没有确认手柄在线。模式切换时可能短暂出现。等待手柄重新连接后再双击刷新。
- **已连接，电量为「—」**　已确认手柄在线，但没有可信的电量值。部分接收器始终向 Windows 返回 100%，组件会忽略这个单独的读数。
- **白灯直读无响应**　如果刚启动驱动，可重新插入接收器。蓝灯模式直接读取 HID，不需要这一步。

</details>

## 蓝牙耳机

已在 vivo TWS 4 上测试。组件显示 Windows 经典蓝牙音频设备提供的单个电量值，无法区分左右耳和充电盒。剩余 11%–20% 时显示黄色，10% 及以下显示红色。

连接多副耳机时，优先显示有读数的设备，再按名称排序。仅支持低功耗蓝牙或使用专用 USB 接收器的耳机可能无法识别。

时间和设备电量可离线使用。设置保存在当前用户的 `HKCU\Software\DeskGlimpse`。设备数据和壁纸留在本机，程序不记录手柄按键。

## 开发与构建

原生版源码位于 [rust/](rust/)。安装 Rust stable 的 `x86_64-pc-windows-msvc` 工具链、MSVC 和 Windows SDK 后，在仓库根目录运行以下命令。

```powershell
cd rust
cargo test --locked --release
cargo build --locked --release
```

构建只生成一个 `DeskGlimpse.exe`，位于 Cargo 目标目录的 `release` 子目录。服务使用同一文件的 `--battery-service` 入口。详见 [Rust 模块说明](rust/README.md#开发)和[服务安装脚本](rust/BatteryService.ps1)。

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。
