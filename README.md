<p align="center">
  <img src="docs/banner.png" width="100%" alt="HeadsetMeter · Windows 11 桌面电量小组件，预览中 vivo TWS 4 剩余 40%，黑武士 4 剩余约 80%">
</p>

<p align="center">
  <a href="https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe"><img src="docs/download.svg" width="220" alt="下载 HeadsetMeter.exe"></a>
</p>

<p align="center">
  Windows 11 x64 &nbsp; · &nbsp; 单文件运行 &nbsp; · &nbsp; 无需联网 &nbsp; · &nbsp; <a href="https://github.com/huahai0202/HeadsetMeter/releases">版本记录</a>
</p>

## 开始使用

[下载 HeadsetMeter.exe](https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe)，把它放到固定目录，双击运行。耳机和手柄的电量会显示在**主屏幕右上角**。无需额外下载图标或安装飞智空间站。

使用其他应用时，只要右上角还露着桌面，就能看到电量。把窗口移到那里，小组件会自然被遮住。想马上查看时，按 <kbd>Win</kbd> + <kbd>D</kbd> 显示桌面。

| 想做什么 | 操作 |
| :--- | :--- |
| 查看电量来源和检查时间 | 将鼠标停在设备图标上，还能看到放大插图 |
| 立即刷新 | 双击文字、图标或电量条 |
| 关闭小组件 | 右键点击小组件，选择 **退出** |
| 收起右键菜单 | 移开鼠标、点击菜单外、切换窗口或按 <kbd>Esc</kbd> |

<details>
<summary><strong>如何设置开机自启或更新版本？</strong></summary>

- **开机自启**　按 <kbd>Win</kbd> + <kbd>R</kbd>，输入 `shell:startup`，回车后把 EXE 的快捷方式放进去。程序不会自行添加启动项。
- **更新版本**　先右键退出旧版，再用新版替换原文件。保留原路径和文件名，已有的启动快捷方式就能继续使用。

</details>

## 设备与读数

### 飞智黑武士 4 · Vader 4 Pro

> [!TIP]
> **白灯模式显示「—」？** 用 2.4 GHz 接收器连接时，长按 <kbd>FN</kbd> + <kbd>A</kbd> 切到蓝灯模式，即可直接读取手柄上报的电量档位。小组件会自动识别新模式。

| 指示灯 | 切换方式 | 电量从哪里来 |
| :--- | :--- | :--- |
| 🔵 **DInput** | <kbd>FN</kbd> + <kbd>A</kbd> | 通过 HID 读取 0 到 5 格电量。每格约 20%，充电时显示「充电中」。 |
| ⚪ **XInput** | <kbd>FN</kbd> + <kbd>X</kbd> | 优先通过飞智 Xbox 过滤驱动查询手柄设备信息（实验性），失败时读取 Windows 电量报告（0–99%）。系统单独返回的 100% 可能是占位值，此时或没有百分比时，尝试显示 XInput 上报的空、低、中、满四档。 |

白灯专用查询无需安装空间站，需单独运行飞智 Xbox 过滤驱动。见[驱动准备、验证和移除](tools/README.md)。没有驱动时使用系统接口。若接收器只报告有线连接且没有可信百分比，或存在多个无法区分的同类设备，小组件显示「—」。切回白灯后不会沿用蓝灯的旧电量。

预览图里的 **80%** 表示手柄上报了 **4 格**。如果游戏只识别 Xbox 手柄，可以长按 <kbd>FN</kbd> + <kbd>X</kbd> 切回白灯。小组件不会主动切换模式或修改手柄设置。

### 蓝牙耳机 · 已在 vivo TWS 4 上测试

读取 Windows 经典蓝牙音频设备上报的电量。连接多副耳机时，优先显示有读数的设备，再按名称排序。

- **电量提醒**　剩余 11% 到 20% 时显示黄色，10% 及以下显示红色。
- **读数范围**　只显示一个电量值，无法区分左右耳和充电盒。没有可用读数时显示「—」。
- **连接限制**　仅支持低功耗蓝牙的耳机或使用专用 USB 接收器的耳机可能无法识别。

<details>
<summary><strong>电量多久刷新一次？会保留哪些数据？</strong></summary>

小组件可见时，每 15 秒检查耳机电量，每 5 秒检查手柄连接，正常情况下约每 15 秒查询一次手柄 HID 电量。实际变化频率取决于设备和驱动。窗口中心和四角附近都被挡住时暂停读取，重新露出时恢复。

DInput 短时无响应时，悬停提示会标明正在沿用上次读数。超过 60 秒仍无新数据就清除旧读数。手柄的初始和最低电量仅保存在内存中，断开或退出后重置。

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
| [Widget.cs](Widget.cs) | 窗口布局、定时刷新和右键菜单 |
| [DesktopMode.cs](DesktopMode.cs) | 桌面层级、遮挡检测和菜单收起逻辑 |
| [AudioDevices.cs](AudioDevices.cs) | 蓝牙耳机识别和电量属性读取 |
| [VaderXbox.cs](VaderXbox.cs) | 白灯模式设备信息查询、回复校验与电量解析 |
| [Gamepad.cs](Gamepad.cs) · [VaderHid.cs](VaderHid.cs) | 手柄识别、Windows 电量报告和 HID 查询 |
| [EarbudArt.cs](EarbudArt.cs) · [VaderArt.cs](VaderArt.cs) | 通过 WPF 绘制设备图标与悬停插图 |

手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。

</details>
