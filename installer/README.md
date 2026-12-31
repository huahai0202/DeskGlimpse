# Windows x64 安装包

在 Windows 上使用 PowerShell 7 和 WiX Toolset 3.14.1 二进制工具。先构建 Rust 发布版，再从仓库根目录运行以下命令。按实际位置修改路径。

```powershell
./installer/build.ps1 -WixBin E:\Tools\wix314 -ExePath E:\RustDev\target\release\DeskGlimpse.exe
```

只发布 `installer/bin/DeskGlimpse-Setup-x64.msi`。版本取自 `rust/Cargo.toml`。升级时递增版本号，保留两套 UpgradeCode。发布包未签名，可用 Release 中的 SHA-256 校验。

- 主包按当前用户安装，只管理自己的快捷方式和 `HKCU\Software\DeskGlimpseInstaller`，不接管个人配置。WiX 的 ICE91 提示对应此安装范围。
- 主包内附的电量服务 MSI 需要管理员权限，将同一份 EXE 安装到 `%ProgramFiles%\DeskGlimpse Battery`，使用 `--battery-service` 启动。服务包不包含飞智驱动。
- 已有手动注册的同名服务时，服务包拒绝覆盖。主包升级后，如需升级由 MSI 安装的服务，重新运行开始菜单中的服务安装项。
