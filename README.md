> **[下载原生 Rust 版 v4.0.0（含独立电量服务）](https://github.com/huahai0202/DeskGlimpse/releases/download/v4.0.0/DeskGlimpse-Service-x64.zip)** · [安装和构建说明](rust/README.md)
> Windows 11 x64，使用 Win32、Direct2D 和 DirectWrite。可单独运行主程序。黑武士 4 白灯模式可选装独立服务，让普通权限的主程序读取电量。下方为旧版 v3.5.6 的说明和下载入口。

<p align="center">
  <img src="docs/banner.svg" width="100%" alt="DeskGlimpse v3.5.6 · Windows 11 透明桌面组件，显示时间、天气、蓝牙耳机和飞智手柄电量">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/download/v3.5.6/DeskGlimpse.exe"><img src="docs/download.svg" width="220" alt="下载 DeskGlimpse.exe"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; 单文件运行 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/DeskGlimpse/releases/tag/v3.5.6">v3.5.6 更新说明</a> &nbsp; · &nbsp; <a href="tools/README.md">白灯驱动说明</a>
</p>

**DeskGlimpse** 是固定在 Windows 主屏幕右上角的透明桌面组件。看一眼时间、天气和耳机、手柄的剩余电量。只要右上角的桌面露出来，就能看到组件，应用窗口可以自然盖住它。

> **从 HeadsetMeter 升级**　先退出旧版，再运行 DeskGlimpse.exe。首次启动会自动沿用原有设置和加密的天气凭据。已设置开机自启的用户，请将启动目标改为新文件。
>
> **从 v3.3.1 升级？** v3.5.5 已切换到和风天气。要继续显示天气，请在「设置 → 天气」中[填写个人 API Host 和 API Key](#配置和风天气)。只看时间和设备电量可以直接运行。

## 桌面预览

| 日常布局 · 深色壁纸 | 交换设备位置 · 浅色壁纸 |
| :---: | :---: |
| ![时钟、晴间多云、今日温度范围和两台设备的电量](docs/clear.png) | ![手柄充电、耳机低电量和明日降温提醒](docs/preview.png) |

| 雨强、预警和降温 · 12 秒动图 | 多条预警 · 按级别排列 |
| :---: | :---: |
| ![雨强图、橙色预警呼吸动画、手柄充电与降温提醒](docs/demo.gif) | ![红色与橙色预警同时出现，底部显示未来两小时雨强柱状图](docs/storm.png) |

预览由 v3.5.5 使用模拟数据绘制。背景用于模拟壁纸，实际组件透明。图中的天气与预警仅供演示。

## 快速上手

1. [下载 DeskGlimpse.exe](https://github.com/huahai0202/DeskGlimpse/releases/download/v3.5.6/DeskGlimpse.exe)，放到固定目录，双击运行。按 <kbd>Win</kbd> + <kbd>D</kbd> 查看桌面。
2. 右键组件，打开 **设置 → 模块**。时间、天气、蓝牙耳机和飞智黑武士 4 可以分别开关。
3. 在 **外观** 中调整颜色、字体、缩放、设备顺序和间距。设置窗口和桌面组件会同步预览。点击 **保存** 或按 <kbd>Ctrl</kbd> + <kbd>S</kbd> 应用设置，按 <kbd>Esc</kbd> 撤销预览。

双击组件可手动刷新。右键菜单提供 **设置** 和 **退出**。自动文字颜色根据 Windows 缓存的静态壁纸选择，使用动态壁纸时可手动指定深浅。

<details>
<summary><strong>如何更新或设置开机自启？</strong></summary>

- **更新**　右键退出旧版，用新版替换原文件，再双击启动。已设置登录任务时，保持文件路径不变即可。
- **登录自启**　按 <kbd>Win</kbd> + <kbd>R</kbd>，输入 `shell:startup`，将程序的快捷方式放入打开的文件夹。
- **白灯模式需要管理员权限直读手柄时**　将程序放在受保护的目录，用任务计划程序设置当前用户登录时以最高权限启动。移除启动文件夹中的重复快捷方式。

</details>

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

<details>
<summary><strong>查看设置面板 · 外观、模块和天气</strong></summary>

源码构建版的设置窗口采用深色半透明背景，无需开启 Windows 透明效果。下图中的设备和天气使用模拟数据。

| 外观与模块 | 天气与提醒 |
| :---: | :---: |
| <img src="docs/settings-appearance.png" alt="字体、缩放和布局"><br><img src="docs/settings-modules.png" alt="模块开关与设备刷新间隔"> | <img src="docs/settings-weather.png" alt="和风天气凭据、城市选择和天气显示"> |

</details>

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
- 耳机默认每 15 秒刷新，手柄每 5 秒刷新。组件被遮挡时暂停轮询设备，重新露出时恢复。

</details>

## 飞智黑武士 4 Pro

**白灯和蓝灯自动识别。** 手柄切换模式后，组件会在下一次刷新时选择对应的读取方式。默认每 5 秒检查一次，也可以双击手柄图标立即刷新，无需重启组件。

| 蓝灯 · 已连接 | 白灯 · 接电未满 | 白灯 · 接电满格 |
| :---: | :---: | :---: |
| ![蓝灯模式下已连接，电量 100%](docs/pad-connected.png) | ![白灯模式下正在充电，估算电量 75%](docs/pad-charging.png) | ![白灯模式下显示已充满，电量 100%，闪电停止](docs/pad-full.png) |

| 手柄模式 | 读取方式 | 使用说明 |
| :--- | :--- | :--- |
| 蓝灯 DInput | 直接读取 HID 设备信息 | 无需安装飞智 Xbox 过滤驱动。若只收到充电码，显示「充电中」和「—」。 |
| 白灯 XInput | 优先读取飞智设备报告，失败时尝试 Windows 和 XInput | 直读依赖[飞智 Xbox 过滤驱动](tools/README.md)。如果只能读取档位，显示空、低、中或满。 |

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

**C# · WPF · .NET Framework 4.x · Win32**　使用 Windows 自带的 C# 编译器，无需下载 NuGet 包。

在 Windows 11 x64 上[下载源码](https://github.com/huahai0202/DeskGlimpse/archive/refs/heads/main.zip)并解压。双击根目录的 [`build.cmd`](build.cmd) 即可构建，或在项目目录中运行以下命令。启动新版本前请先退出已运行的小组件。

```powershell
.\build.cmd
.\DeskGlimpse.exe
```

运行 `.\build.cmd test` 可以单独编译并执行 `tests` 目录中的六组测试，覆盖设备协议、刷新、界面、状态持久化、天气接口和天气提醒。测试程序生成在 `bin\tests` 中，不覆盖正式程序。界面测试需要 Windows 桌面会话，手柄与天气边界用例使用模拟数据。

<details>
<summary><strong>源码结构与设计参考</strong></summary>

| 文件 | 职责 |
| :--- | :--- |
| [Dashboard.cs](Dashboard.cs) · [Panel.cs](Panel.cs) · [Preferences.cs](Preferences.cs) | 布局、温度条、天气提醒与动画 |
| [Settings.cs](Settings.cs) · [SettingsTheme.cs](SettingsTheme.cs) · [Place.cs](Place.cs) · [Wallpaper.cs](Wallpaper.cs) | 设置、城市搜索和壁纸亮度 |
| [DeviceRow.cs](DeviceRow.cs) | 耳机和手柄的共用布局、状态和电量条 |
| [RainNotice.cs](RainNotice.cs) | 降雨提醒的去重、关闭和本地保存 |
| [QWeather.cs](QWeather.cs) · [WeatherSettings.cs](WeatherSettings.cs) | 和风天气凭据、连接测试与网络请求 |
| [WeatherSignals.cs](WeatherSignals.cs) · [WeatherPanel.cs](WeatherPanel.cs) · [AlertDetails.cs](AlertDetails.cs) | 雨强图、降温提醒、预警排序和原文展示 |
| [Widget.cs](Widget.cs) · [SmoothText.cs](SmoothText.cs) | 数字时钟、窗口布局、文字超采样、定时刷新和右键菜单 |
| [XuanchengWeather.cs](XuanchengWeather.cs) · [DayArt.cs](DayArt.cs) | 天气查询与天气图标绘制 |
| [DesktopMode.cs](DesktopMode.cs) | 桌面层级、遮挡检测和菜单收起逻辑 |
| [AudioDevices.cs](AudioDevices.cs) | 蓝牙耳机识别和电量属性读取 |
| [VaderXbox.cs](VaderXbox.cs) | 白灯模式设备信息查询、回复校验与电量解析 |
| [VaderHid.cs](VaderHid.cs) | 蓝灯模式 HID 接口识别、设备信息查询与回复校验 |
| [Gamepad.cs](Gamepad.cs) | 双模式自动识别、Windows 电量报告和 XInput 档位 |
| [EarbudArt.cs](EarbudArt.cs) · [VaderArt.cs](VaderArt.cs) | 通过 WPF 绘制设备图标 |

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。

</details>
