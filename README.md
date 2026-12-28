<p align="center">
  <img src="docs/banner.png" width="100%" alt="HeadsetMeter v3.3.1 · Windows 11 透明桌面组件，显示时间、天气、蓝牙耳机和飞智手柄电量">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe"><img src="docs/download.svg" width="220" alt="下载 HeadsetMeter.exe"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; 单文件运行 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/HeadsetMeter/releases/tag/v3.3.1">v3.3.1 更新说明</a> &nbsp; · &nbsp; <a href="tools/README.md">白灯驱动说明</a>
</p>

**HeadsetMeter** 把时钟、天气和设备电量放在主屏幕右上角。组件背景透明，应用窗口可以自然遮住它。即使正在操作其他窗口，只要露出这块桌面，就能看到读数。

**v3.3.1** 支持[黑武士 4 Pro 白灯与蓝灯自动识别](#飞智黑武士-4-pro)，并校准了刺客信条联名款的满电读数。

## 桌面预览

| 深色壁纸 · 连接、充电与降雨提醒 | 浅色壁纸 · 手柄在上、耳机在下 |
| :---: | :---: |
| ![10 秒动画，展示手柄连接、充电、充满和降雨提醒的出现与关闭](docs/demo.gif) | ![浅色壁纸，黑武士 4 充电中，耳机低电量，底部显示降雨提醒](docs/preview.png) |

桌面和手柄预览使用 v3.3.1 与示例数据绘制。背景模拟壁纸，点击图片可查看原图。

## 快速上手

1. [下载 HeadsetMeter.exe](https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe)，放到固定目录，双击运行。按 <kbd>Win</kbd> + <kbd>D</kbd> 即可查看桌面。
2. 右键点击组件，选择 **设置 → 天气**。默认地点为安徽宣州，输入城市名或拼音，搜索并选中自己的城市。
3. 打开 **模块**，保留需要的内容。切到 **外观** 调整缩放、排列和间距，桌面会实时预览。满意后点击 **保存** 或按 <kbd>Ctrl</kbd> + <kbd>S</kbd>。

双击时间、设备图标或电量条可立即刷新。右键选择 **退出** 可关闭程序。

<details>
<summary><strong>如何更新或设置开机自启？</strong></summary>

- **更新**　右键退出旧版，用新版替换原文件，再双击启动。已设置登录任务时，保持文件路径不变即可。
- **登录自启**　按 <kbd>Win</kbd> + <kbd>R</kbd>，输入 `shell:startup`，将程序的快捷方式放入打开的文件夹。
- **白灯模式需要管理员权限直读手柄时**　将程序放在受保护的目录，用任务计划程序设置当前用户登录时以最高权限启动。移除启动文件夹中的重复快捷方式。

</details>

## 设置与实时预览

| 外观 | 模块 | 天气 |
| :---: | :---: | :---: |
| ![文字颜色、字体、缩放、动画与排列](docs/settings-appearance.png) | ![显示内容与设备刷新间隔](docs/settings-modules.png) | ![预报地点、温度范围与降雨提醒](docs/settings-weather.png) |

- **外观**　默认使用浅色文字。自动模式根据 Windows 缓存的静态壁纸选择文字颜色。动态壁纸可手动指定深浅。可以对调左右两列，也可以交换耳机和手柄的位置。
- **模块**　时间与日期、天气与气温、蓝牙耳机、飞智黑武士 4 可分别开关。耳机默认每 15 秒刷新，手柄每 5 秒刷新。组件被遮挡时暂停轮询设备，重新露出时恢复。
- **天气**　可单独开关今日高低温和降雨提醒，调整刷新间隔和降雨概率阈值。也可直接输入地点和坐标，例如 `宣州,30.94658,118.7495`。

**想撤销预览？** 点击「取消」、按 <kbd>Esc</kbd> 或直接关闭设置窗口即可恢复。预览期间，后台刷新和降雨提醒仍按已保存的设置运行。

## 天气与降雨提醒

天气图标随昼夜和天气变化，支持晴、多云、雾、雨、雪、雷暴和冰雹等天气。温度条左侧是今日最低温，右侧是最高温，白点标出当前气温。时钟使用电脑本地时间，天气预报使用北京时间。

**降雨提醒会留在组件下方，点击整条提醒的任意位置即可关闭。** 未关闭的提醒会在重启后恢复，新提醒在原位更新。

<details>
<summary><strong>什么时候会提醒？天气数据来自哪里？</strong></summary>

默认每 15 分钟更新一次预报。启用提醒后，即使组件被其他窗口遮挡，也会检查当前及随后两个小时的预报。降水概率达到设定值（默认 60%）且预报并非纯雪时触发提醒。两次提醒至少间隔 2 小时。提醒中的时间指预报时段，实际开始降雨的时间可能不同。

天气和城市搜索由 [Open-Meteo](https://open-meteo.com/) 提供（[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)）。程序将气温取整，并将天气代码转换为中文和图标。搜索时发送城市名，查询预报时使用选定坐标，无需系统定位权限。天气缓存 45 分钟后失效。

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

**为什么绿灯时从 80% 变成了 100%？** 实测黑武士 4 刺客信条联名款（机型 91）亮绿灯时，两种模式都返回 `04`。v3.3.1 据此调整了这款手柄的换算方式。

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

时间和设备电量可离线使用。设置保存在当前用户的 `HKCU\Software\HeadsetMeter`。设备数据和壁纸留在本机，程序不记录手柄按键。

## 开发与构建

**C# · WPF · .NET Framework 4.x · Win32**　使用 Windows 自带的 C# 编译器，无需下载 NuGet 包。

在 Windows 11 x64 上[下载源码](https://github.com/huahai0202/HeadsetMeter/archive/refs/heads/main.zip)并解压。双击根目录的 [`build.cmd`](build.cmd) 即可构建，或在项目目录中运行以下命令。启动新版本前请先退出已运行的小组件。

```powershell
.\build.cmd
.\HeadsetMeter.exe
```

运行 `.\build.cmd test` 可以单独编译并执行 `tests` 目录中的协议、模式切换、刷新、界面和状态测试。测试程序生成在 `bin\tests` 中，不覆盖正式程序。界面测试需要 Windows 桌面会话，手柄与天气边界用例使用模拟数据。

<details>
<summary><strong>源码结构与设计参考</strong></summary>

| 文件 | 职责 |
| :--- | :--- |
| [Dashboard.cs](Dashboard.cs) · [Panel.cs](Panel.cs) · [Preferences.cs](Preferences.cs) | 布局、温度条、天气提醒与动画 |
| [Settings.cs](Settings.cs) · [SettingsTheme.cs](SettingsTheme.cs) · [Place.cs](Place.cs) · [Wallpaper.cs](Wallpaper.cs) | 设置、城市搜索和壁纸亮度 |
| [DeviceRow.cs](DeviceRow.cs) | 耳机和手柄的共用布局、状态和电量条 |
| [RainNotice.cs](RainNotice.cs) | 降雨提醒的去重、关闭和本地保存 |
| [OpenMeteo.cs](OpenMeteo.cs) | 城市搜索与天气预报的请求、超时和响应大小限制 |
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
