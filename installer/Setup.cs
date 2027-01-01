using System;
using System.IO;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media.Imaging;
using System.Windows.Markup;
using System.Windows.Interop;

[ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IFileDialog {
    [PreserveSig] int Show(IntPtr owner);
    void SetFileTypes(); void SetFileTypeIndex(); void GetFileTypeIndex(); void Advise(); void Unadvise();
    void SetOptions(uint options); void GetOptions(out uint options);
    void SetDefaultFolder(); void SetFolder(); void GetFolder(); void GetCurrentSelection();
    void SetFileName(); void GetFileName(); void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string title);
    void SetOkButtonLabel(); void SetFileNameLabel(); void GetResult(out IShellItem item);
}
[ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"),InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IShellItem {
    void BindToHandler(); void GetParent(); void GetDisplayName(uint format,[MarshalAs(UnmanagedType.LPWStr)] out string path);
}

class Setup {
    readonly Package p=new Package();
    Window w;
    T Get<T>(string name) { return (T)w.FindName(name); }
    Button Btn(string name) { return Get<Button>(name); }
    CheckBox Box(string name) { return Get<CheckBox>(name); }
    TextBox Folder { get { return Get<TextBox>("folder"); } }
    bool removing,busy,done;
    void Browse() {
        var dialog=(IFileDialog)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7")));
        uint options;
        dialog.GetOptions(out options);
        dialog.SetOptions(options|0x60);
        dialog.SetTitle("选择安装位置");
        if(dialog.Show(new WindowInteropHelper(w).Handle)!=0) return;
        IShellItem item;
        string path;
        dialog.GetResult(out item);
        item.GetDisplayName(0x80058000,out path);
        Folder.Text=Package.Same(Path.GetFileName(path),"DeskGlimpse")?path:Path.Combine(path,"DeskGlimpse");
    }
    void Status(string text) {
        var label=Get<TextBlock>("status");
        label.Text=text;
        label.Visibility=Visibility.Visible;
    }
    void ConfirmRemove() {
        removing=true;
        Get<StackPanel>("options").Visibility=Btn("remove").Visibility=Visibility.Collapsed;
        Get<TextBlock>("subtitle").Text="卸载 DeskGlimpse";
        Status("将移除桌面程序和快捷方式，保留个人设置和备忘。已启用的后台功能将继续运行。");
        Btn("go").Content="确认卸载";
    }
    async void Execute() {
        if(done){ w.Close(); return; }
        if(busy) return;
        busy=true;
        bool desktop=Box("desktop").IsChecked==true;
        bool service=!removing && Box("battery").IsChecked==true && !Package.Service;
        string path=Folder.Text.Trim();
        var progress=Get<ProgressBar>("progress");
        progress.Visibility=Visibility.Visible;
        w.IsEnabled=false;
        try {
            Status(removing?"正在卸载…":"正在更新程序和快捷方式…");
            await Task.Run(delegate {
                p.Validate(path);
                if(removing) p.Remove(); else p.Install(desktop);
            });
            done=true;
            Get<StackPanel>("options").Visibility=Btn("remove").Visibility=Visibility.Collapsed;
            Get<TextBlock>("subtitle").Text=removing?"卸载完成":"安装完成";
            Btn("go").Content="完成";
            if(service) {
                Status("主程序已安装，正在启用手柄电量读取…");
                int code=await Task.Run(()=>Package.InstallBattery());
                if(code!=0) { Status(code==3010?"手柄电量读取将在重启电脑后生效。":"主程序已安装。未能启用手柄电量读取，返回码 "+code+"。"); return; }
            }
            Status(removing?"个人配置和备忘已保留。":p.Folder);
            if(!removing && Box("launch").IsChecked==true) {
                Process.Start(new ProcessStartInfo(p.App){WorkingDirectory=p.Folder});
                busy=false;
                w.Close();
            }
        } catch(Exception ex) { Status((done?"安装后操作未完成。":"")+ex.Message); }
        finally { busy=false; w.IsEnabled=true; progress.Visibility=Visibility.Collapsed; }
    }
    void Run(string[] args) {
        var installed=p.Installed;
        if(installed!=null) {
            p.Folder=installed;
            // Use a temporary maintenance host so uninstall can remove the installed executable.
            if(Package.Same(Package.Self,p.Setup)) {
                string temp=Path.Combine(Path.GetTempPath(),"DeskGlimpse-"+Guid.NewGuid()+".exe");
                File.Copy(Package.Self,temp);
                Process.Start(temp,Array.IndexOf(args,"/uninstall")>=0?"/uninstall":"/repair");
                return;
            }
        }
        using(var stream=Package.Resource("ui")) w=(Window)XamlReader.Load(stream);
        using(var stream=Package.Resource("logo")) {
            var logo=new IconBitmapDecoder(stream,BitmapCreateOptions.PreservePixelFormat,BitmapCacheOption.OnLoad);
            foreach(var frame in logo.Frames) if(frame.PixelWidth==256) w.Icon=Get<Image>("logo").Source=frame;
        }
        Get<TextBlock>("version").Text="v"+Package.Version;
        Folder.Text=installed??Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Programs\DeskGlimpse");
        if(installed!=null) {
            Folder.IsReadOnly=true;
            Btn("browse").Visibility=Visibility.Collapsed;
            Btn("remove").Visibility=Visibility.Visible;
            Box("desktop").IsChecked=File.Exists(p.Desktop);
            Btn("go").Content=File.Exists(p.App)&&FileVersionInfo.GetVersionInfo(p.App).FileVersion!=Package.Version?"更新版本":"修复安装";
            if(Array.IndexOf(args,"/uninstall")>=0) ConfirmRemove();
        }
        if(Package.Service) {
            Get<Expander>("advanced").Visibility=Visibility.Collapsed;
        }
        Btn("browse").Click+=delegate { try{ Browse(); } catch(Exception e){ Status(e.Message); } };
        Btn("close").Click+=delegate { w.Close(); };
        Btn("go").Click+=delegate { Execute(); };
        Btn("remove").Click+=delegate { ConfirmRemove(); };
        w.Closing+=(s,e)=>e.Cancel=busy;
        w.MouseLeftButtonDown+=(s,e)=>{if(e.GetPosition(w).Y<110)w.DragMove();};
#if TEST
        Smoke.Run(w);
#else
        w.ShowDialog();
#endif
    }
    [STAThread] static int Main(string[] args) {
        try {
            bool first;
            using(var gate=new System.Threading.Mutex(true,@"Local\DeskGlimpseSetup",out first)) {
                if(!first && !gate.WaitOne(3000)) return 1;
                try { new Setup().Run(args);return 0; }
                finally { gate.ReleaseMutex(); }
            }
        }
        catch(Exception ex) {
#if TEST
            Console.Error.WriteLine(ex);
#else
            MessageBox.Show(ex.Message,"DeskGlimpse");
#endif
            return 1;
        }
    }
}
