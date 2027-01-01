using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using Microsoft.Win32;

sealed class Package {
    public static readonly string Self = Assembly.GetExecutingAssembly().Location;
    public static readonly string Version = Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
    const string Windows = @"Software\Microsoft\Windows\CurrentVersion\";
    public string Key = Windows + @"Uninstall\DeskGlimpse";
    public string Run = Windows + "Run";
    public string Desktop = Link(Environment.SpecialFolder.DesktopDirectory);
    public string Start = Link(Environment.SpecialFolder.Programs);
    public string Installed { get { return (string)Registry.GetValue(@"HKEY_CURRENT_USER\"+Key,"InstallLocation",null); } }
    public string Folder;
    public string App { get { return Path.Combine(Folder,"DeskGlimpse.exe"); } }
    public string Setup { get { return Path.Combine(Folder,"DeskGlimpseSetup.exe"); } }
    public static bool Service { get { return Registry.GetValue(@"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\DeskGlimpseBattery","ImagePath",null)!=null; } }
    public static Stream Resource(string name) { return Assembly.GetExecutingAssembly().GetManifestResourceStream(name); }
    static string Link(Environment.SpecialFolder place) { return Path.Combine(Environment.GetFolderPath(place),"DeskGlimpse.lnk"); }
    public static bool Same(string a,string b) { return string.Equals(a,b,StringComparison.OrdinalIgnoreCase); }
    public static string Quote(string s) { return "\""+s+"\""; }
    public void Validate(string path) {
        if (string.IsNullOrWhiteSpace(path) || path.Length < 3 || path[1]!=':' || path[2]!='\\')
            throw new IOException("请选择本机的安装文件夹。");
        Folder=Path.GetFullPath(path).TrimEnd('\\');
        if (Folder.Length<4 || Folder.Length>210 || (Installed!=null && !Same(Installed,Folder)))
            throw new IOException("请选择有效的应用子目录。");
        if (Installed==null && (File.Exists(App)||File.Exists(Setup)))
            throw new IOException("该目录已有程序，请选择新的文件夹。");
        foreach(var p in Process.GetProcessesByName("DeskGlimpse")) {
            using(p) {
                if(p.SessionId==0) continue;
                string exe;
                try { exe=p.MainModule.FileName; } catch { continue; }
                if(Same(exe,App)) throw new IOException("请先右键退出桌面的 DeskGlimpse，再重试。");
            }
        }
    }
    void Shortcut(string path,bool create) {
        if(!create && !File.Exists(path)) return;
        dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
        dynamic link=shell.CreateShortcut(path);
        if(File.Exists(path) && !Same((string)link.TargetPath,App)) return;
        if(!create) { File.Delete(path); return; }
        link.TargetPath=App;
        link.WorkingDirectory=Folder;
        link.IconLocation=App+",0";
        link.Save();
    }
    void Startup(bool remove) {
        using(var k=Registry.CurrentUser.OpenSubKey(Run,true)) {
            if(k==null) return;
            var s=(k.GetValue("DeskGlimpse") as string ?? "").Trim('"');
            if(Same(s,App)) {
                if(remove) k.DeleteValue("DeskGlimpse",false);
            } else if(!remove && Same(s,Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),@"Programs\DeskGlimpse\DeskGlimpse.exe")) && !File.Exists(s))
                k.SetValue("DeskGlimpse",Quote(App));
        }
    }
    static void Replace(string path,Stream input) {
        var tmp=path+"."+Guid.NewGuid().ToString("N");
        try {
            using(var file=File.Open(tmp,FileMode.CreateNew,FileAccess.Write)) input.CopyTo(file);
            if(File.Exists(path)) File.Replace(tmp,path,null);
            else File.Move(tmp,path);
        } finally { File.Delete(tmp); }
    }
    public void Install(bool desktop) {
        Directory.CreateDirectory(Folder);
        if(!Same(Self,Setup)) using(var source=File.OpenRead(Self)) Replace(Setup,source);
        using(var k=Registry.CurrentUser.CreateSubKey(Key)) {
            k.SetValue("InstallLocation",Folder);
            k.SetValue("DisplayName","DeskGlimpse");
            k.SetValue("Publisher","huahai0202");
            k.SetValue("UninstallString",Quote(Setup)+" /uninstall");
            k.SetValue("ModifyPath",Quote(Setup)+" /repair");
            k.SetValue("DisplayIcon",App+",0");
            using(var input=new GZipStream(Resource("app"),CompressionMode.Decompress)) Replace(App,input);
            k.SetValue("DisplayVersion",Version);
        }
        Shortcut(Start,true);
        Shortcut(Desktop,desktop);
        Startup(false);
    }
    public void Remove() {
        if(!Same(Installed,Folder) || Installed==null) throw new IOException("没有找到已安装的版本。");
        File.Delete(App);
        Shortcut(Start,false);
        Shortcut(Desktop,false);
        Startup(true);
        File.Delete(Setup);
        Registry.CurrentUser.DeleteSubKey(Key);
        if(Directory.Exists(Folder) && Directory.GetFileSystemEntries(Folder).Length==0) Directory.Delete(Folder);
    }
    public static int InstallBattery() {
        var path=Path.Combine(Path.GetTempPath(),"DeskGlimpse-"+Guid.NewGuid()+".msi");
        try {
            using(var src=Resource("battery"))
            using(var f=File.Open(path,FileMode.CreateNew,FileAccess.Write)) src.CopyTo(f);
            using(var proc=Process.Start(Path.Combine(Environment.SystemDirectory,"msiexec.exe"),"/i "+Quote(path)+" /passive /norestart")) {
                proc.WaitForExit();
                return proc.ExitCode;
            }
        } finally { File.Delete(path); }
    }
}
