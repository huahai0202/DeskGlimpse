# DeskGlimpse · Windows 原生 Rust 版

适用于 Windows 11 x64。Tao 封装 Win32 窗口和消息循环，Direct2D 软件渲染目标绘制预乘透明度的 BGRA 位图，DirectWrite 负责文字排版。通过 UpdateLayeredWindow 合成透明桌面、预警和设置窗口。文本输入使用 Win32 EDIT。设备图标和天气动画内嵌，运行不依赖浏览器、WebView2 或 .NET。

## 运行和回退

退出正在运行的旧版后，双击本目录的 DeskGlimpse.exe。每个 Windows 登录会话只运行一个实例。新旧版共用单实例锁，重复启动会直接返回。右键组件打开设置或退出，双击刷新，点击同一条预警展开或收起。设置中按 Ctrl+S 保存，按 Esc 撤销预览。新进程带 `--settings` 参数启动时会同时打开设置。

设置沿用当前用户注册表 `HKCU\Software\DeskGlimpse` 的 OptionsV4 格式。天气 Host 和密钥通过用户 DPAPI 保护，换电脑需重新配置。保存设置会影响使用同一注册表的旧版。如需回退，退出 Rust 版后启动原来的 EXE。程序不会替换启动项，也不会安装手柄驱动。

## 可选的白灯电量服务

主程序按普通用户权限启动。白灯模式下，独立 Windows 服务 `DeskGlimpseBattery` 使用 LocalSystem 权限访问已安装的飞智过滤驱动，启动类型为自动。它每约 3 秒查询一次匹配的手柄，只向 HKLM 的易失性注册表项 `SYSTEM\CurrentControlSet\Services\DeskGlimpseBattery\Live` 写入时间戳、估算百分比和接电标志。同机用户可读这些值。服务不接收客户端命令，不接触天气凭据。停止服务后清除读数，主程序也会忽略超过 9 秒的旧数据，继续尝试原有读取方式。

从可信构建中将 DeskGlimpse.exe 和 DeskGlimpseBattery.exe 放在 BatteryService.ps1 旁。退出正在运行的组件，在管理员 PowerShell 中运行一次 `.\BatteryService.ps1 Install`。安装目录为 `%ProgramFiles%\DeskGlimpseNative`。安装脚本会执行一次服务重启检查，结果见安装目录中的 Install.log。以后使用普通权限启动该目录下的 DeskGlimpse.exe。

如果已有指向旧版 Program Files 安装路径的 DeskGlimpse 交互式登录任务，可在安装时追加 `-MigrateLogonTask`。脚本将任务备份为 PreviousTask.xml，保留原有触发器并将任务改为普通权限启动新版。默认安装只设置服务自启。

在管理员 PowerShell 中运行 `.\BatteryService.ps1 Remove` 可停止并删除服务，若有任务备份则恢复原任务。文件和备份保留在安装目录中。安装及移除均不变更驱动或系统 UAC 策略。

## 开发

安装 Rust stable 的 x86_64-pc-windows-msvc 工具链、MSVC 和 Windows SDK 后，在包含 Cargo.toml 的目录中运行以下命令。

```powershell
cargo test --locked --release
cargo build --locked --release
cargo run --locked --release
```

可执行文件位于 Cargo 目标目录的 release 子目录中。已配置 CARGO_TARGET_DIR 时以其值为准。第一次构建需要联网下载 Cargo.lock 中锁定的依赖。

- src/main.rs 管理主事件循环、后台任务、单实例、设置草稿和三种窗口。
- src/desktop.rs 处理桌面层级、遮挡检测、托管窗口定位、字体枚举和壁纸明暗判断。
- src/config.rs 处理旧配置迁移、校验、注册表和 DPAPI。
- src/devices.rs 使用 Windows 蓝牙、配置管理器、WinRT、HID、XInput 和已有飞智过滤驱动查询电量。
- src/weather.rs 处理和风天气、GeoAPI、天气缓存、降雨提醒、预警去重和降温提示。
- src/paint.rs 管理 Direct2D、DirectWrite、位图、裁剪、命中区域和分层窗口。
- src/ui.rs 绘制桌面和气象预警详情。src/form.rs 实现设置、原生输入和实时预览。
- assets 下的 PNG 由原项目 EarbudArt、VaderArt 和 DayArt 绘制。每张天气精灵图按 12 列、10 行排列 120 帧，单帧 96 × 96 像素，桌面按每秒 20 帧播放，每轮 6 秒，build.rs 在构建时嵌入这些资源。

## 界面与动画

- 预警行和详情窗口都采用透明底。文字沿用桌面明暗设置，点击预警行可展开或收起详情。
- 天气、耳机和手柄不会弹出悬停信息。雨强图保留每个时段的数值提示。
- 设备图标按 DPI 和组件缩放比例重采样，并缓存到下次尺寸改变。关闭「启用动画」即可显示静态图标。

## 使用说明

- 在设置的天气页输入和风天气凭据。已保存密钥时留空可沿用。输入城市名、拼音或「名称,纬度,经度」再搜索。点击输入框后按 Enter 提交输入，Esc 先取消当前编辑。
- 在字体列表、天气页和预警详情上滚动鼠标滚轮。预警较多时点击某条可优先显示对应内容，再次点击同一条可收起。
- 黑武士 4 白灯直读依赖原有过滤驱动，失败时回退到 Windows 电池报告和 XInput 档位。连接状态与电量数据独立，未获取到电量时显示「—」。
