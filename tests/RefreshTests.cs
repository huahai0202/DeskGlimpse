using System;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Shapes;
using System.Windows.Media;
using System.Windows.Media.Imaging;

class RefreshTests {
    static T Field<T>(Widget w,string name) {
        return (T)typeof(Widget).GetField(name,BindingFlags.NonPublic|BindingFlags.Instance).GetValue(w);
    }
    static void Check(bool ok,string reason) {
        if(!ok) throw new Exception(reason);
    }
    static void CheckNoHover(DependencyObject element) {
        Check(ToolTipService.GetToolTip(element)==null,"Unexpected tooltip on "+element.GetType().Name);
        foreach(object child in LogicalTreeHelper.GetChildren(element)) {
            var nested=child as DependencyObject;
            if(nested!=null) CheckNoHover(nested);
        }
    }
    static Gamepad.Sample Pad(int percent) {
        return new Gamepad.Sample(Gamepad.State.Connected,percent) { VendorXbox=true };
    }
    static byte[] WeatherBytes(string value,int code) {
        string json="{\"validTime\":\"2026-12-28T04:15Z\",\"temperature\":{\"value\":"+value+
            "},\"condition\":{\"code\":\""+code+"\",\"text\":\"小雪\"}}";
        return System.Text.Encoding.UTF8.GetBytes(json);
    }
    static XuanchengWeather ParseWeather(string value,int code) {
        using(var stream=new System.IO.MemoryStream(WeatherBytes(value,code)))
            return XuanchengWeather.Parse(stream);
    }
    static void CheckText() {
        var label=new SmoothText {Text="已连接 80%",FontSize=13,Foreground=Brushes.White};
        foreach(double scale in new double[]{1,1.25,1.5,2}) {
            VisualTreeHelper.SetRootDpi(label,new DpiScale(scale,scale));
            label.Measure(new Size(120,32));
            label.Arrange(new Rect(0,0,120,32));
            label.UpdateLayout();
            int width=(int)(120*scale),height=(int)(32*scale);
            var frame=new RenderTargetBitmap(width,height,96*scale,96*scale,PixelFormats.Pbgra32);
            frame.Render(label);
            var data=new byte[width*height*4];
            frame.CopyPixels(data,width*4,0);
            int edges=0,solid=0;
            for(int i=3;i<data.Length;i+=4) {
                if(data[i]>16 && data[i]<240)edges++;
                if(data[i]>=240)solid++;
            }
            Check(edges>20 && solid>10,"Missing glyphs or antialiasing at scale "+scale);
        }
    }
    static void CheckDay(Widget w) {
        var now=new DateTime(2026,12,31,23,59,47);
        w.UpdateClock(now);
        Check(Field<SmoothText>(w,"clockText").Text=="23:59","24-hour clock");
        var clock=Field<SmoothText>(w,"clockText");
        Check(clock.FontSize==46 && clock.HorizontalAlignment==HorizontalAlignment.Center,"Digital clock layout");
        var time=clock.Text;
        w.UpdateClock(now.AddSeconds(1));
        Check(Object.ReferenceEquals(time,clock.Text),"Clock repainted during same minute");
        w.UpdateClock(now.AddSeconds(13));
        Check(Field<SmoothText>(w,"clockText").Text=="00:00" &&
              Field<SmoothText>(w,"dateText").Text=="1月1日   星期五","Date rollover");
        var sample=ParseWeather("-3.5",400);
        w.PresentWeather(sample);
        Check(Field<SmoothText>(w,"degrees").Text=="-4°C" && Field<SmoothText>(w,"city").Text=="宣州  ·  小雪","Winter reading");
        var utc=new DateTimeOffset(2026,12,28,4,15,0,TimeSpan.Zero);
        Check(sample.Fresh(utc) && !sample.Fresh(utc.AddMinutes(45)),"Timestamp and expiration");
        var bytes=WeatherBytes("11.5",0);
        Check(XuanchengWeather.ReadFresh(bytes,utc.AddMinutes(44)).Degrees==12,"Fresh cached reading");
        Check(XuanchengWeather.ReadFresh(bytes,utc.AddMinutes(45))==null &&
              XuanchengWeather.ReadFresh(bytes,utc.AddMinutes(-20))==null,"Stale or future cache");
        Check(XuanchengWeather.ReadFresh(new byte[]{123,34},utc)==null &&
              XuanchengWeather.ReadFresh(new byte[8193],utc)==null,"Invalid cache");
        Check(Widget.RetryDelay(1).TotalSeconds==3 && Widget.RetryDelay(2).TotalSeconds==10 &&
              Widget.RetryDelay(12).TotalSeconds==120,"Weather retry schedule");
        Check(ParseWeather("null",0)==null && ParseWeather("900",0)==null,"Bad temperature");
        w.PresentWeather(null);
        Check(Field<SmoothText>(w,"degrees").Text=="—°C" && Field<SmoothText>(w,"city").Text=="宣州 · 待设置","Offline state");
        foreach(XuanchengWeather.Sky sky in Enum.GetValues(typeof(XuanchengWeather.Sky)))
            Check(DayArt.Weather(sky).IsFrozen,"Weather icon");
    }
    [STAThread]
    static int Main() {
        var w=new Widget(new Preferences());
        try {
            CheckText();
            CheckDay(w);
            var h=new AudioDevices.Headset {Name="Test",Battery=80};
            var dot=w.audioRow.Dot;
            var padDot=w.padRow.Dot;
            var status=w.audioRow.Status;
            var padState=w.padRow.Status;
            CheckNoHover(w);
            Check(w.ContextMenu!=null && w.ContextMenu.Items.Count==2,"Two menu items");
            Check((string)((MenuItem)w.ContextMenu.Items[0]).Header=="设置" &&
                  (string)((MenuItem)w.ContextMenu.Items[1]).Header=="退出","Settings followed by Exit");
            var fill=w.audioRow.Fill;
            var padFill=w.padRow.Fill;
            w.Present(h,null);
            w.PresentPad(Pad(80));
            var a=dot.Fill;
            var b=padDot.Fill;
            var c=status.Foreground;
            var d=fill.Background;
            var e=padFill.Background;
            int changed=0;
            for(int i=0;i<100;i++) {
                w.Present(h,null);
                w.PresentPad(Pad(80));
                if(a!=dot.Fill || b!=padDot.Fill || c!=status.Foreground ||
                    d!=fill.Background || e!=padFill.Background) changed++;
            }
            Console.WriteLine("Repeated readings with replaced brushes: {0}/100",changed);
            Check(changed==0,"Unnecessary repaint");
            h.Battery=79;
            w.Present(h,null);
            w.PresentPad(Pad(60));
            Check(dot.Fill==a && padDot.Fill==b && status.Foreground==c,"Stable indicators");
            Check(w.Title.Contains("79%") && w.Title.Contains("60%"),"Changed values");
            CheckNoHover(w);
            h.Battery=20;
            w.Present(h,null);
            Check(status.Text=="电量低" && a!=dot.Fill,"Low battery");
            var low=dot.Fill;
            h.Battery=10;
            w.Present(h,null);
            Check(low!=dot.Fill,"Critical battery");
            w.Present(null,"未连接");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Offline));
            Check(status.Text=="未连接" && padState.Text=="未连接" && fill.Width==0 && padFill.Width==0,"Disconnect");
            h.Battery=80;
            w.Present(h,null);
            w.PresentPad(Pad(80));
            Check(status.Text=="已连接" && padState.Text=="已连接" && padFill.Width>0,"Reconnect");
            w.PresentPad(Gamepad.Sample.FromXbox(100,2,1));
            Check(w.padRow.Number.Text=="低","Fallback level");
            w.Present(null,"读取失败");
            CheckNoHover(w);
            Console.WriteLine("Refresh behavior passed");
            return 0;
        } catch(Exception ex) {Console.WriteLine(ex.Message);return 1;}
        finally {w.Close();}
    }
}
