<p align="center">
  <img src="docs/banner.png" width="100%" alt="HeadsetMeter · Windows 11 桌面小组件，左侧为数字时钟与宣州天气，右侧为 vivo TWS 4 和黑武士 4 的电量">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe"><img src="docs/download.svg" width="220" alt="下载 HeadsetMeter.exe"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; 单文件运行 &nbsp; · &nbsp; 仅天气需要联网 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/HeadsetMeter/releases">版本记录</a>
</p>

## 开始使用

[下载 HeadsetMeter.exe](https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe)，把它放到固定目录，双击运行。**主屏幕右上角**会显示透明小组件。左侧是时间、日期和宣州天气，右侧是蓝牙耳机与手柄的连接状态和电量。无需额外下载图标或安装飞智空间站。

使用其他应用时，只要右上角还露着桌面，就能看到电量。把窗口移到那里，小组件会自然被遮住。想马上查看时，按 <kbd>Win</kbd> + <kbd>D</kbd> 显示桌面。

| 想做什么 | 操作 |
| :--- | :--- |
| 立即刷新 | 双击文字、图标或电量条 |
| 关闭小组件 | 右键点击小组件，选择 **退出** |
| 收起右键菜单 | 移开鼠标、点击菜单外、切换窗口或按 <kbd>Esc</kbd> |

<details>
<summary><strong>如何设置开机自启或更新版本？</strong></summary>

- **开机自启**　飞智直读需要管理员权限。可将程序安装到受保护的目录，并用任务计划程序配置当前用户登录时以最高权限启动。不要同时保留启动文件夹里的旧快捷方式。
- **更新版本**　先右键退出旧版，再用新版替换原文件。登录任务指向的路径应与新版一致。

</details>

<details>
<summary><strong>查看浅色壁纸下的效果</strong></summary>

<p align="center">
  <img src="docs/preview.png" width="518" alt="浅色壁纸预览，16:36，宣州晴，10°C，vivo TWS 4 电量 80%，黑武士 4 电量 60%">
</p>

图中使用示例数据。灰色为壁纸背景，小组件本身透明。

</details>

## 设备与读数

### 时间与宣州天气

大号数字时钟采用 24 小时制，显示电脑本地时间，下方是日期和星期。气温、天气图标和地名整体居中，与时钟对齐。天气地点固定为安徽省宣城市宣州区。天气来自 [Open-Meteo](https://open-meteo.com/)（[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)），摄氏温度按整数显示，天气代码转换为中文和图标。

小组件可见时约每 15 分钟更新一次天气。仅请求宣州城区的固定坐标，无需系统定位权限。启动时先显示上次成功读取且未满 45 分钟的天气。只在当前用户的 `HKCU\Software\HeadsetMeter\XuanzhouWeather` 缓存一条响应。请求失败后，分别等待 3 秒、10 秒、30 秒、1 分钟，随后每 2 分钟重试。没有有效读数时显示「—°C」和获取或重试状态。时间、耳机和手柄电量可离线使用。

### 飞智黑武士 4 · Vader 4 Pro

本版只检测 **XInput 白灯模式**。连接 2.4 GHz 接收器，长按 <kbd>FN</kbd> + <kbd>X</kbd> 切到白灯。小组件不会主动切换模式或修改手柄设置。

优先通过[飞智 Xbox 过滤驱动](tools/README.md)读取设备信息，无需安装飞智空间站。机型 91 上报 4 格时显示约 80%。若启动驱动后仍未显示电量，请重新插入接收器。

直读不可用时，先检查 Windows 电量报告（0–99%），再尝试 XInput 的空、低、中、满四档。接收器可能固定返回 100%，单独这个值不能证明已经充满。无可信读数时显示「—」。

### 蓝牙耳机 · 已在 vivo TWS 4 上测试

读取 Windows 经典蓝牙音频设备上报的电量。连接多副耳机时，优先显示有读数的设备，再按名称排序。

- **电量提醒**　剩余 11% 到 20% 时显示黄色，10% 及以下显示红色。
- **读数范围**　只显示一个电量值，无法区分左右耳和充电盒。没有可用读数时显示「—」。
- **连接限制**　仅支持低功耗蓝牙的耳机或使用专用 USB 接收器的耳机可能无法识别。

<details>
<summary><strong>电量多久刷新一次？会保留哪些数据？</strong></summary>

小组件可见时，每 15 秒检查耳机电量，每 5 秒检查手柄连接并在已连接时查询白灯电量。实际变化频率取决于设备和驱动。窗口中心和四角附近都被挡住时暂停读取，重新露出时恢复。

设备查询与显示都在本机完成，不记录手柄按键。

</details>

## 开发与构建

**C# · WPF · .NET Framework 4.x · Win32**　使用 Windows 自带的 C# 编译器，无需下载 NuGet 包。

在 Windows 11 x64 上[下载源码](https://github.com/huahai0202/HeadsetMeter/archive/refs/heads/main.zip)并解压。双击根目录的 [`build.cmd`](build.cmd) 即可构建，或在项目目录中运行以下命令。启动新版本前请先退出已运行的小组件。

```powershell
.\build.cmd
.\HeadsetMeter.exe
```

<details>
<summary><strong>源码结构与设计参考</strong></summary>

| 文件 | 职责 |
| :--- | :--- |
| [Widget.cs](Widget.cs) · [SmoothText.cs](SmoothText.cs) | 数字时钟、窗口布局、文字超采样、定时刷新和右键菜单 |
| [XuanchengWeather.cs](XuanchengWeather.cs) · [DayArt.cs](DayArt.cs) | 宣州天气查询与天气图标绘制 |
| [DesktopMode.cs](DesktopMode.cs) | 桌面层级、遮挡检测和菜单收起逻辑 |
| [AudioDevices.cs](AudioDevices.cs) | 蓝牙耳机识别和电量属性读取 |
| [VaderXbox.cs](VaderXbox.cs) | 白灯模式设备信息查询、回复校验与电量解析 |
| [Gamepad.cs](Gamepad.cs) | 白灯手柄识别、Windows 电量报告和 XInput 档位 |
| [EarbudArt.cs](EarbudArt.cs) · [VaderArt.cs](VaderArt.cs) | 通过 WPF 绘制设备图标 |

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。

</details>
