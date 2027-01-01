<p align="center">
  <img src="docs/banner.svg" width="100%" alt="DeskGlimpse v4.5.0 · Windows 11 原生 Rust 透明桌面组件">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/download/v4.5.0/DeskGlimpse-Setup-4.5.0-x64.exe"><img src="docs/setup.svg" width="220" alt="下载中文安装版 EXE"></a>
  <a href="https://github.com/huahai0202/DeskGlimpse/releases/latest/download/DeskGlimpse.exe"><img src="docs/download.svg" width="220" alt="下载单文件版 EXE"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/DeskGlimpse/releases/tag/v4.5.0">v4.5.0 更新说明与校验值</a> &nbsp; · &nbsp; <a href="rust/README.md">运行说明</a> &nbsp; · &nbsp; <a href="rust/src">Rust 源码</a>
</p>

**DeskGlimpse** 是一款适用于 Windows 11 的透明桌面工具。你可以把时间、天气和设备电量放在第一页，把番茄钟和系统性能放在第二页，也可以只留一个音乐播放器。滚动鼠标滚轮即可翻页。

**[下载安装版（Windows x64）](https://github.com/huahai0202/DeskGlimpse/releases/download/v4.5.0/DeskGlimpse-Setup-4.5.0-x64.exe)** · [下载免安装版](https://github.com/huahai0202/DeskGlimpse/releases/download/v4.5.0/DeskGlimpse.exe) · [更新说明与 SHA-256 校验值](https://github.com/huahai0202/DeskGlimpse/releases/tag/v4.5.0)

双击单个 EXE 即可运行。界面由 Rust、Win32、Direct2D 和 DirectWrite 实现，无需 WebView2 或 .NET。主程序使用普通权限，可选的手柄电量服务也集成在同一文件中。

## v4.5.0 更新

- 拖动组件详情顶部可移动窗口。切换详情与设置页时保留位置，面板底色和透明度跟随月历。
- 计时器可独立置顶，切换应用或查看其他组件时继续显示。月历、亮度、音量、麦克风、耳机和手柄面板也支持置顶。再次点击图钉取消置顶。
- 倒计时运行中支持加一分钟，秒表可记圈。剪贴板和亮度列表支持滚轮翻页。

## 主要功能

- **自由分页**　从 27 个组件中挑选常用项。进入「展开整理」新增页面，跨页拖动组件，或删除空页。第一页没放满也能用下一页。
- **主题与布局**　六种主题色，支持单列、双列、跨列及每个组件独立的大小、颜色和不透明度。可选择显示器、拖动定位、吸附边缘或锁定位置。
- **桌面快捷操作**　直接开关移动热点、调整音量、切换麦克风静音。网络延迟可测网关、指定 IPv4，或测量 ChatGPT 网站的 HTTPS 响应时间。
- **Codex 额度**　通过本机 Cockpit Tools CLI 查看脱敏账号、5 小时和每周剩余额度。浏览账号后需确认才能切换。
- **本地备份**　保存设置、备忘或休息日时，程序会尝试在 `%LOCALAPPDATA%\DeskGlimpse\Backups` 保留当前和上一份文件。备忘为明文，请勿公开分享备份。

## 27 个组件

| 用途 | 可选组件 |
| --- | --- |
| 日程与天气 | 时间与日期、天气与气温、近期备忘、倒数日、下班倒计时、休假倒计时 |
| 设备与音频 | 蓝牙耳机、手柄、音乐播放器、输出音量、麦克风、音频频谱 |
| 专注与时间 | 计时器、番茄钟、久坐提醒、时间进度、开机时长 |
| 网络与系统 | 实时网速、网络延迟、移动热点、系统性能、硬件温度、磁盘空间 |
| 桌面工具 | 剪贴板、屏幕亮度、截图与录屏 |
| 开发工具 | Codex 额度 |

[查看组件用法和数据来源](rust/README.md#自由组合布局)

## 快速上手

1. 启动程序，按 <kbd>Win</kbd> + <kbd>D</kbd> 查看桌面。右键组件打开「设置」或退出。
2. 在「组件」里添加、移除或拖动排序。选中卡片可调整样式，点击「仅显示此项」可单独显示一个组件。
3. 点击「展开整理」管理页面。将组件拖到目标页，点击「完成整理」，再按 <kbd>Ctrl</kbd> + <kbd>S</kbd> 保存。
4. 在「外观」调整字体、缩放和透明度，在「布局」调整显示器、位置和间距，在「通用」管理登录启动、节能和动画。
5. 点击日期打开月历，选中一天可写备忘、设置休息日或倒数日。近期备忘显示从今天起七天内的安排。

<p align="center">
  <img src="docs/rust-settings.png" width="680" alt="DeskGlimpse 组件设置，左侧拖动排序，右侧调整选中组件的样式">
</p>

## 音乐与设备

- **音乐播放**　通过 Windows 媒体会话显示封面、歌名和艺人，可切歌、暂停或拖动进度条。播放器未开放的操作会变灰。
- **同步歌词**　在「组件 → 音乐播放器 → 歌词设置」中指定 FLAC 目录，支持逐字高亮及单行、双行显示。联网匹配需另行开启，开启后本地未匹配的歌名和歌手会发送到 LRCLIB。
- **设备电量**　选中蓝牙耳机或手柄，进入「设备设置」自定义名称。设备连接时图标渐亮，充电时电量条显示流光。

## 一个程序，两种运行方式

**安装版**　退出桌面程序，运行 DeskGlimpse-Setup-4.5.0-x64.exe。安装向导使用 .NET Framework 4.8，默认按当前用户安装。旧 MSI 版请先卸载或选择不同目录。新版可通过 Windows「已安装的应用」修复或卸载。

**免安装版**　双击 `DeskGlimpse.exe` 以普通权限显示桌面组件。时钟、天气、音乐、耳机和手柄 DInput 模式都可直接使用。

黑武士 4 的 XInput 电量直读需要[飞智过滤驱动](tools/README.md)。已配置电量服务时，Windows 在开机时用 `--battery-service` 参数启动同一个 EXE。任务管理器中会看到两个同名进程，只有后台服务使用系统权限。详见[电量服务说明](rust/README.md#可选的白灯电量服务)。

## 配置和风天气

1. 在[和风控制台](https://console.qweather.com/project)创建项目，添加 **API KEY** 类型的凭据。按需启用下表中的接口。可参阅[项目与凭据说明](https://dev.qweather.com/docs/configuration/project-and-key/)。
2. 从[控制台设置](https://console.qweather.com/setting)复制个人 **API Host**，在组件的 **设置 → 组件 → 天气与气温 → 天气设置** 中填写 Host 和 API Key，点击 **测试连接**。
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
| **气象预警** | 按级别排列，红色和橙色优先，图标可开启呼吸动画 | 点击预警展开透明详情，再点同一条收起，点击其他预警可切换。超过三条可展开查看全部，解除或到期后自动移除。点击单条预警右侧的 × 可移除，在「设置 → 通用」可恢复当前地点已移除的有效预警。 |
| **明日降温** | 明日最高温比今天低至少 5°C，阈值可调 | 点击关闭当天的降温提醒 |

这些功能可在 **设置 → 组件 → 天气与气温 → 天气设置** 中分别开关。提醒只显示在组件内，不发送系统通知。

<details>
<summary><strong>刷新频率和数据来源</strong></summary>

- 天气数据来自[和风天气](https://www.qweather.com/)。实况默认每 15 分钟刷新，缓存最多保留 45 分钟。高低温和逐小时预报通常每小时刷新。
- 开启雨强图或降雨提醒后，每 5 分钟检查分钟降水。气象预警独立刷新，默认每 5 分钟检查一次。
- 城市搜索使用[和风 GeoAPI](https://dev.qweather.com/docs/api/geoapi/city-lookup/)，天气按选定坐标查询，无需系统定位权限。
- 耳机默认每 15 秒刷新，手柄每 5 秒刷新。桌面组件被遮挡且设置窗口关闭时，主程序暂停轮询设备，电量服务仍按自己的周期读取手柄。

</details>

## 飞智黑武士 4 Pro

**白灯和蓝灯自动识别。** 手柄切换模式后，组件会在下一次刷新时选择对应的读取方式。默认每 5 秒检查一次，也可以双击手柄图标立即刷新，无需重启组件。

| 手柄模式 | 读取方式 | 使用说明 |
| :--- | :--- | :--- |
| 蓝灯 DInput | 直接读取 HID 设备信息 | 无需安装飞智 Xbox 过滤驱动。若只收到充电码，显示「充电中」和「—」。 |
| 白灯 XInput | 优先读取电量服务的近期报告，缺失时尝试驱动直读、Windows 和 XInput | 直读依赖[飞智 Xbox 过滤驱动](tools/README.md)。如果只能读取档位，显示空、低、中或满。 |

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

月历、备忘、时间和设备电量可离线使用。设置保存在当前用户的 `HKCU\Software\DeskGlimpse`。设备数据和壁纸留在本机，程序不记录手柄按键。

## 开发与构建

原生版源码位于 [rust/](rust/)。安装 Rust stable 的 `x86_64-pc-windows-msvc` 工具链、MSVC 和 Windows SDK 后，在仓库根目录运行以下命令。

```powershell
cd rust
cargo test --locked --release
cargo build --locked --release
```

构建只生成一个 `DeskGlimpse.exe`，位于 Cargo 目标目录的 `release` 子目录。服务使用同一文件的 `--battery-service` 入口。详见 [Rust 模块说明](rust/README.md#开发)。

生成中文安装包请参阅 [EXE 安装包构建说明](installer/README.md)。

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。
