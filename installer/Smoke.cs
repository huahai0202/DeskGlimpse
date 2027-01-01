using System;
using System.IO;
using System.Diagnostics;
using System.Linq;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

static class Smoke {
    public static void Run(Window w) {
        var args=Environment.GetCommandLineArgs();
        var card=(FrameworkElement)w.Content;
        card.Measure(new Size(w.Width,1000));
        card.Arrange(new Rect(0,0,w.Width,card.DesiredSize.Height));
        card.UpdateLayout();
        var bmp=new RenderTargetBitmap((int)w.Width*2,(int)Math.Ceiling(card.ActualHeight)*2,192,192,PixelFormats.Pbgra32);
        bmp.Render(card);
        var enc=new PngBitmapEncoder();
        enc.Frames.Add(BitmapFrame.Create(bmp));
        using(var file=File.Create(args[2])) enc.Save(file);
        var id="DeskGlimpseTest-"+Guid.NewGuid();
        var root=Directory.CreateDirectory(Path.Combine(Path.GetTempPath(),id)).FullName;
        var p=new Package { Key=@"Software\"+id,Run=@"Software\"+id+"-run",
            Desktop=Path.Combine(root,"desktop.lnk"), Start=Path.Combine(root,"start.lnk") };
        p.Validate(Path.Combine(root,"中文 安装"));
        var timer=Stopwatch.StartNew();
        p.Install(true);
        Console.WriteLine("Install {0} ms",timer.ElapsedMilliseconds);
        if(!File.Exists(p.Desktop)||!File.Exists(p.Start)||!File.Exists(p.Setup)||p.Installed!=p.Folder)throw new Exception("install");
        var note=Path.Combine(p.Folder,"personal.txt");
        File.WriteAllText(note,"keep");
        p.Install(false);
        if(File.Exists(p.Desktop)||!File.Exists(p.Start))throw new Exception("shortcut preference");
        File.Delete(p.App);
        timer.Restart();
        p.Install(true);
        Console.WriteLine("Repair {0} ms",timer.ElapsedMilliseconds);
        if(!File.ReadAllBytes(p.App).SequenceEqual(File.ReadAllBytes(args[1])))throw new Exception("repair");
        timer.Restart();
        p.Remove();
        Console.WriteLine("Uninstall {0} ms",timer.ElapsedMilliseconds);
        if(File.Exists(p.Desktop)||File.Exists(p.Start)||File.Exists(p.Setup)||File.Exists(p.App)||p.Installed!=null||File.ReadAllText(note)!="keep") throw new Exception("uninstall");
        File.Delete(note);
        Directory.Delete(p.Folder);
        Directory.Delete(root);
    }
}
