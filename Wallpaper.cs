using System;
using System.IO;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Win32;

internal static class Wallpaper {
    // Read only Windows' cached wallpaper. No screenshot or foreground window capture.
    internal static bool IsLight(double screenRatio,Rect region) {
        try {
            var path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
                @"Microsoft\Windows\Themes\TranscodedWallpaper");
            if(!File.Exists(path))return false;
            var img=new BitmapImage();
            using(var stream=File.Open(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)) {
                img.BeginInit();img.DecodePixelWidth=240;img.CacheOption=BitmapCacheOption.OnLoad;
                img.StreamSource=stream;img.EndInit();img.Freeze();
            }
            var b=new FormatConvertedBitmap(img,PixelFormats.Bgra32,null,0);
            int w=b.PixelWidth,h=b.PixelHeight;
            if(w<=0||h<=0||h>4096)return false;
            var buf=new byte[w*h*4]; b.CopyPixels(buf,w*4,0);
            string style=Registry.GetValue(@"HKEY_CURRENT_USER\Control Panel\Desktop","WallpaperStyle","10") as string;
            double ratio=w/(double)h,sx=1,sy=1;
            if(style=="10"||style=="22"){sx=Math.Min(1,screenRatio/ratio);sy=Math.Min(1,ratio/screenRatio);}
            if(style=="6"){sx=Math.Max(1,screenRatio/ratio);sy=Math.Max(1,ratio/screenRatio);}
            double sum=0;
            for(int x=0;x<16;x++)for(int y=0;y<10;y++){
                int i=(int)(w*(.5+sx*(region.X+region.Width*(x+.5)/16-.5)));
                int j=(int)(h*(.5+sy*(region.Y+region.Height*(y+.5)/10-.5)));
                if(i<0||i>=w||j<0||j>=h)continue;
                int p=(j*w+i)*4;
                sum+=.213*buf[p+2]+.715*buf[p+1]+.072*buf[p];
            }
            return sum/160>151;
        }catch(Exception){return false;}
    }
}
