<p align="center">
  <img src="docs/banner.svg" width="100%" alt="DeskGlimpse v4.0.0 · Windows 11 原生 Rust 透明桌面组件">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/latest/download/DeskGlimpse.exe"><img src="docs/download.svg" width="220" alt="下载单文件版 EXE"></a>
  &nbsp;
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/latest/download/DeskGlimpse-Service-x64.zip"><img src="docs/download-service.svg" width="220" alt="下载含电量服务的完整包 ZIP"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/DeskGlimpse/releases/tag/v4.0.0">v4.0.0 更新说明与校验值</a> &nbsp; · &nbsp; <a href="rust/README.md">安装、迁移与卸载</a> &nbsp; · &nbsp; <a href="rust/src">Rust 源码</a>
</p>

**DeskGlimpse** 在主屏幕右上角显示时间、天气、蓝牙耳机和飞智黑武士 4 的电量。组件贴在桌面上，打开应用窗口就能自然盖住它。点击气象预警可以展开透明详情，再点一次即可收起。

v4.0.0 使用 **Rust、Win32、Direct2D 和 DirectWrite**，无需安装 WebView2 或 .NET。天气动画每秒 20 帧，设备图标随屏幕缩放调整。主程序以普通权限运行。

## 选择下载

| 下载 | 适用场景 | 启动方式 |
| --- | --- | --- |
| [单文件版 · EXE](https://github.com/huahai0202/DeskGlimpse/releases/latest/download/DeskGlimpse.exe) | 时钟、天气、蓝牙耳机、黑武士 4 蓝灯模式 | 双击 `DeskGlimpse.exe` |
| [完整包 · ZIP](https://github.com/huahai0202/DeskGlimpse/releases/latest/download/DeskGlimpse-Service-x64.zip) | 黑武士 4 白灯模式，需要独立服务读取电量和接电状态 | 解压后按下方说明安装服务，主程序仍以普通权限运行 |

**从旧版升级**　先右键退出旧组件。新版沿用当前 Windows 用户的设置和已加密的天气凭据。已有登录任务的用户可查看[迁移说明](rust/README.md#可选的白灯电量服务)，避免重复自启。

## 快速上手

1. 启动主程序，按 <kbd>Win</kbd> + <kbd>D</kbd> 查看桌面。双击组件可手动刷新，右键可打开设置或退出。
2. 在 **设置 → 模块** 中选择要显示的内容。在 **外观** 中调整字体、明暗、缩放、设备顺序和间距，桌面会同步预览。
3. 需要天气时，在 **设置 → 天气** 中[配置和风天气](#配置和风天气)。只看时间和设备电量可以离线使用。
4. 点击 **保存** 或按 <kbd>Ctrl</kbd> + <kbd>S</kbd> 应用更改。点击 **取消** 可撤销预览。

<p align="center">
  <img src="docs/rust-settings.png" width="680" alt="Rust 版透明设置窗口，预览时钟、天气、耳机与手柄布局">
  <br><sub>原生 Rust 版设置预览，设备与天气使用模拟数据。</sub>
</p>

## 可选的独立电量服务

黑武士 4 **蓝灯 DInput** 模式可直接通过 HID 读取。**白灯 XInput** 模式的飞智直读需要已安装并运行的[飞智 Xbox 过滤驱动](tools/README.md)。完整包提供电量服务，驱动需另行准备。

退出组件，解压完整包，在解压目录打开管理员 PowerShell，执行一次安装命令。

```powershell
.\BatteryService.ps1 Install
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

低档位按比例估算，仍待放电验证。白灯模式下，组件根据接电状态和电量档位推断「充电中」或「已充满」。充电期间也可能上报 `04`，**判断充电是否结束，请以手柄的充电指示灯为准。**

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

构建会生成主程序 `DeskGlimpse.exe` 和后台服务 `DeskGlimpseBattery.exe`。详见 [Rust 模块说明](rust/README.md#开发)和[服务安装脚本](rust/BatteryService.ps1)。根目录的 `build.cmd` 仅用于旧版 C# 项目。

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。
