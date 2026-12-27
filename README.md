# HeadsetMeter

Windows 桌面电量小组件，在主屏幕右上角显示蓝牙耳机和飞智黑武士 4 的连接状态与电量。透明背景，普通应用窗口可以自然遮住它，露出这块桌面时就能看到读数。

[下载 HeadsetMeter.exe](https://github.com/huahai0202/HeadsetMeter/releases/latest/download/HeadsetMeter.exe) · [查看发布记录](https://github.com/huahai0202/HeadsetMeter/releases)

<img src="docs/preview.png" alt="小组件预览，vivo TWS 4 显示 40%，黑武士 4 显示 80%" width="300">

## 使用

在 Windows 11 x64 上测试。下载后将 EXE 保存到固定目录，双击运行。图标由程序绘制，无需另存图片或安装飞智空间站。

| 操作 | 效果 |
| --- | --- |
| 双击文字、图标或电量条 | 立即刷新两台设备 |
| 鼠标停在设备图标上 | 查看放大插图、读数和检查时间 |
| 右键点击，选择「退出」 | 关闭小组件 |
| 按 Win + D | 显示桌面，查看被其他窗口挡住的小组件 |

小组件位置固定，透明空白处的点击会传给桌面。程序不会自行设置开机启动。如需登录时启动，按 Win + R，输入 `shell:startup`，将 EXE 的快捷方式放进打开的文件夹。

## 设备与电量

**蓝牙耳机**
使用 Windows 经典蓝牙音频设备上报的电量，已在 vivo TWS 4 上测试。多副耳机同时连接时，优先选择有电量读数的设备，再按名称排序。仅显示一个电量值，无法区分左右耳和充电盒。纯低功耗蓝牙设备或专用接收器可能无法识别。

**飞智黑武士 4（Vader 4 Pro）**
使用 2.4 GHz USB 接收器时，手柄模式决定了可获取的电量信息。小组件自动识别模式，不会更改手柄设置。

| 模式 | 切换方式 | 读数含义 |
| --- | --- | --- |
| DInput 蓝灯 | 长按 FN + A | 通过 HID 查询手柄上报的 0 到 5 格电量，每格约 20%。4 格显示为 80%，充电时显示「充电中」。 |
| XInput 白灯 | 长按 FN + X | 使用 Windows 电量报告。接收器可能一直返回 100%，无法据此判断是否充满。 |

悬停在手柄图标上可查看读数来源。DInput 短时无响应时会标注缓存状态，超过 60 秒仍无新数据就清除旧读数。初始和最低电量只在本次连接期间保留。

## 刷新与隐私

小组件可见时，每 15 秒检查耳机电量，每 5 秒检查手柄连接，正常情况下约每 15 秒查询一次手柄 HID 电量。窗口中心及四角附近都被遮住时暂停读取，重新露出时恢复。实际变化频率取决于设备和驱动。

设备查询和显示都在本机完成。程序无需联网，不记录手柄按键。

## 从源码构建

在 Windows 11 x64 上下载并解压源码，双击根目录的 `build.cmd`，或在项目目录下用 PowerShell 执行以下命令。

```powershell
.\build.cmd
.\HeadsetMeter.exe
```

脚本调用系统自带的 .NET Framework 4.x C# 编译器，引用 WPF 和 Windows Runtime 元数据，无需下载 NuGet 包。运行新构建前，请先退出正在运行的旧版本。

| 文件 | 用途 |
| --- | --- |
| [Widget.cs](Widget.cs) | WPF 窗口、定时刷新和右键菜单 |
| [DesktopMode.cs](DesktopMode.cs) | 桌面层级与遮挡检测 |
| [AudioDevices.cs](AudioDevices.cs) | 蓝牙音频设备识别与电量属性读取 |
| [Gamepad.cs](Gamepad.cs) · [VaderHid.cs](VaderHid.cs) | 手柄识别、系统电量报告与 HID 查询 |
| [EarbudArt.cs](EarbudArt.cs) · [VaderArt.cs](VaderArt.cs) | 耳机和手柄图标绘制 |

## 参考

- 手柄通信参考 [Wireless-Device-Battery-Monitor-CN 的 Vader 4 协议说明](https://github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md)。
- 图标外观参考 [vivo TWS 4](https://shop.vivo.com.cn/product/10009469) 和 [黑武士 4 Pro 黑旗联名款](https://furper.com/products/flydigi-vader-4-pro-wireless-gaming-controller)。
