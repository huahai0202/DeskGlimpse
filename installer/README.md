# DeskGlimpse 安装器 · Windows x64

主程序使用原生 Rust。安装向导使用系统自带的 .NET Framework 4.8 和 WPF，按当前用户安装。构建需要 Windows SDK 的 rc.exe 和 PowerShell 7。

在仓库根目录执行，按本机情况调整工具路径和 Cargo 输出路径。

```powershell
cargo build --manifest-path rust/Cargo.toml --locked --release --bin DeskGlimpse
./installer/build.ps1 -ExePath E:\RustDev\target\release\DeskGlimpse.exe
```

脚本先在临时目录和独立的 HKCU 测试键内验证安装、文件修复和卸载，生成 obj/preview.png。测试通过后发布 installer/bin/DeskGlimpse-Setup-<版本号>-x64.exe。默认不签名。

- 安装前退出正在使用目标目录的桌面程序。旧 MSI 的维护入口仍由 Windows Installer 管理，请勿将两个版本安装在同一目录。
- 安装目录保留 DeskGlimpseSetup.exe 供 Windows「已安装的应用」调用。卸载仅清理本程序文件、对应快捷方式、启动项和卸载注册信息。个人配置和备忘保留。
