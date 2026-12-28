using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Shapes;
using System.Windows.Threading;
using System.Threading.Tasks;
using System.Reflection;
using System.Globalization;

[assembly: AssemblyTitle("耳机电量")]
[assembly: AssemblyDescription("时间、宣州天气、蓝牙耳机与飞智手柄电量")]
[assembly: AssemblyVersion("2.8.4.0")]

internal class Widget : Window {
    static SolidColorBrush Ink(string hex) {
        var b=(SolidColorBrush)new BrushConverter().ConvertFromString(hex);
        b.Freeze(); return b;
    }
    static LinearGradientBrush Gradient(string a,string b,double angle) {
        return new LinearGradientBrush(Ink(a).Color,Ink(b).Color,angle);
    }
    static SmoothText Label(double size,string color,FontWeight weight) {
        return new SmoothText {FontSize=size,Foreground=Ink(color),FontWeight=weight,
            VerticalAlignment=VerticalAlignment.Center};
    }
    readonly SmoothText name=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly SmoothText status=Label(12,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText number=Label(28,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText unit=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly Ellipse dot=new Ellipse {Width=6,Height=6,Margin=new Thickness(0,1,6,0)};
    readonly Border fill=new Border {CornerRadius=new CornerRadius(3),HorizontalAlignment=HorizontalAlignment.Left};
    readonly Image buds=new Image();
    string audioAccent;
    readonly DispatcherTimer timer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(15)};
    bool busy,closing;

    readonly DispatcherTimer padTimer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(5)};
    readonly Image padIcon=new Image();
    readonly StackPanel padSub=new StackPanel {Orientation=Orientation.Horizontal,Margin=new Thickness(1,2,0,0)};
    readonly SmoothText padState=Label(12,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText padNumber=Label(28,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText padUnit=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly Border padFill=new Border {CornerRadius=new CornerRadius(3),HorizontalAlignment=HorizontalAlignment.Left};
    readonly Ellipse padDot=new Ellipse {Width=6,Height=6,Margin=new Thickness(0,1,6,0)};
    readonly Grid padRow=new Grid {Height=60,Width=216,Margin=new Thickness(0,16,0,0)};
    bool pollingPad;
    string headphoneTitle="耳机电量";

    const double LeftWidth=180, ContentWidth=LeftWidth+216;
    readonly Image weatherIcon=new Image();
    readonly SmoothText clockText=Label(46,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText dateText=Label(13,"#F5FAFF",FontWeights.SemiBold);
    readonly SmoothText degrees=Label(31,"#FFFFFF",FontWeights.SemiBold);
    readonly SmoothText city=Label(12.5,"#F2F8FF",FontWeights.SemiBold);
    readonly DispatcherTimer minuteTimer=new DispatcherTimer();
    readonly DispatcherTimer weatherRetry=new DispatcherTimer();
    DateTimeOffset nextWeather, lastAttempt;
    int failures;
    XuanchengWeather weather;
    XuanchengWeather.Sky? shownSky;
    bool fetching;

    StackPanel CreateWeatherRow() {
        var row=new StackPanel {Orientation=Orientation.Horizontal,Height=60,
            HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Bottom};
        weatherIcon.Width=weatherIcon.Height=46;
        row.Children.Add(weatherIcon);
        var text=new StackPanel {MinWidth=54,Margin=new Thickness(9,-3,0,0),VerticalAlignment=VerticalAlignment.Center};
        degrees.SmallSuffixLength=2;
        degrees.HorizontalAlignment=city.HorizontalAlignment=HorizontalAlignment.Center;
        city.Margin=new Thickness(0,-1,0,0);
        text.Children.Add(degrees);
        text.Children.Add(city);
        row.Children.Add(text);
        return row;
    }
    Grid CreateDayPanel() {
        // Center both rows within the same column, leaving the device gutter outside it.
        const double dayWidth=144;
        var left=new Grid {Width=dayWidth,HorizontalAlignment=HorizontalAlignment.Left};
        var timeRow=new Canvas {Height=68,VerticalAlignment=VerticalAlignment.Top};
        clockText.HorizontalAlignment=dateText.HorizontalAlignment=HorizontalAlignment.Center;
        var timeLine=new Grid {Width=dayWidth,Height=60};
        var dateLine=new Grid {Width=dayWidth,Height=22};
        timeLine.Children.Add(clockText);
        dateLine.Children.Add(dateText);
        Canvas.SetTop(timeLine,-11);
        Canvas.SetTop(dateLine,41);
        timeRow.Children.Add(timeLine);
        timeRow.Children.Add(dateLine);
        var weatherRow=CreateWeatherRow();
        System.Windows.Automation.AutomationProperties.SetHelpText(weatherRow,
            "宣州气温由 Open-Meteo 提供，https://open-meteo.com/，CC BY 4.0，已取整。");
        left.Children.Add(timeRow);
        left.Children.Add(weatherRow);
        UpdateClock(DateTime.Now);
        weather=XuanchengWeather.Cached();
        PresentWeather(weather);
        return left;
    }
    internal void UpdateClock(DateTime now) {
        string time=now.ToString("HH:mm",CultureInfo.InvariantCulture);
        if(clockText.Text!=time)clockText.Text=time;
        string date=now.Month+"月"+now.Day+"日   星期"+"日一二三四五六"[(int)now.DayOfWeek];
        if(dateText.Text!=date)dateText.Text=date;
        minuteTimer.Interval=TimeSpan.FromMilliseconds(60030-now.Second*1000-now.Millisecond);
    }
    internal void PresentWeather(XuanchengWeather value) {
        var sky=value==null ? XuanchengWeather.Sky.Unknown : value.Icon;
        if(shownSky!=sky) {
            shownSky=sky;
            weatherIcon.Source=DayArt.Weather(sky);
        }
        string t=(value==null ? "—" : value.Degrees.ToString(CultureInfo.InvariantCulture))+"°C";
        string label=value==null || value.Description=="" ? "宣州" : "宣州  ·  "+value.Description;
        if(degrees.Text!=t)degrees.Text=t;
        if(city.Text!=label)city.Text=label;
    }
    internal static TimeSpan RetryDelay(int failures) {
        return TimeSpan.FromSeconds(failures==1 ? 3 : failures==2 ? 10 :
            failures==3 ? 30 : failures==4 ? 60 : 120);
    }
    void ScheduleRetry() {
        weatherRetry.Stop();
        if(!timer.IsEnabled || failures==0 || closing)return;
        var wait=nextWeather-DateTimeOffset.UtcNow;
        weatherRetry.Interval=wait>TimeSpan.Zero ? wait : TimeSpan.FromMilliseconds(100);
        weatherRetry.Start();
    }
    async void RefreshDay(bool manual=false) {
        if(closing)return;
        UpdateClock(DateTime.Now);
        var now=DateTimeOffset.UtcNow;
        if(weather!=null && !weather.Fresh(now)) {
            weather=null;
            PresentWeather(null);
            nextWeather=now;
        }
        if(fetching)return;
        var limit=TimeSpan.FromSeconds(weather==null ? 3 : 30);
        if(now>=lastAttempt && (manual ? now-lastAttempt<limit : now<nextWeather)) {
            if(!weatherRetry.IsEnabled)ScheduleRetry();
            return;
        }
        weatherRetry.Stop();
        fetching=true;
        lastAttempt=now;
        if(weather==null && failures==0)city.Text="宣州  ·  获取中";
        XuanchengWeather read=null;
        try {read=await Task.Run(()=>XuanchengWeather.Fetch());}
        catch(Exception) { /* Keep the clock and device readings available offline. */ }
        finally {fetching=false;}
        if(closing)return;
        now=DateTimeOffset.UtcNow;
        if(read!=null && read.Fresh(now)) {
            weather=read;
            PresentWeather(read);
            failures=0;
            nextWeather=now.AddMinutes(15);
        } else {
            if(weather==null || !weather.Fresh(now)) {
                if(weather!=null)PresentWeather(null);
                weather=null;
                if(city.Text!="宣州  ·  重试中")city.Text="宣州  ·  重试中";
            }
            nextWeather=now+RetryDelay(++failures);
            ScheduleRetry();
        }
    }

    void CreatePadRow() {
        padIcon.Width=50;
        padIcon.Height=35;
        padIcon.HorizontalAlignment=HorizontalAlignment.Left;
        padIcon.VerticalAlignment=VerticalAlignment.Center;
        padIcon.Margin=new Thickness(-5,0,0,0);
        padIcon.Source=VaderArt.Render(400,true);
        RenderOptions.SetBitmapScalingMode(padIcon,BitmapScalingMode.HighQuality);
        var head=new Grid {Height=40,VerticalAlignment=VerticalAlignment.Top};
        head.Children.Add(padIcon);
        padRow.Children.Add(head);
        var title=Label(15,"#FFFFFF",FontWeights.Bold);
        title.Text="黑武士4";
        var text=new StackPanel {Margin=new Thickness(53,0,0,0),VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Left};
        text.Children.Add(title);
        padSub.Children.Add(padDot);
        padSub.Children.Add(padState);
        text.Children.Add(padSub);
        head.Children.Add(text);
        var right=new StackPanel {Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right,VerticalAlignment=VerticalAlignment.Center};
        padUnit.Text="%";padUnit.Margin=new Thickness(2,9,0,0);
        right.Children.Add(padNumber);
        right.Children.Add(padUnit);
        head.Children.Add(right);
        var meter=new Grid {Height=5,VerticalAlignment=VerticalAlignment.Bottom};
        meter.Children.Add(new Border {CornerRadius=new CornerRadius(3),Background=Ink("#C4EBF3F9")});
        meter.Children.Add(padFill);
        padRow.Children.Add(meter);
        PresentPad(new Gamepad.Sample(Gamepad.State.Checking));
    }

    internal void PresentPad(Gamepad.Sample sample) {
        var state=sample.Connection;
        var p=sample.Percent;
        string band=sample.XboxLevel;
        bool online=state==Gamepad.State.Connected;
        string connection=online ? "已连接" :
            state==Gamepad.State.Detected ? "已识别" : state==Gamepad.State.Offline ? "未连接" :
            state==Gamepad.State.Checking ? "检测中" : "状态未知";
        string accent=!online ? (state==Gamepad.State.Detected ? "#FFD181" : "#DCE6EF") :
            p<=10 ? "#FF817D" : p<=20 ? "#FFCB70" : "#75FFD6";
        // Replacing an identical brush also invalidates the shared shadow.
        // Keep the connection indicator independent of battery refreshes.
        if(padState.Text!=connection) {
            padState.Text=connection;
            padIcon.Opacity=online ? 1.0 : .66;
            padDot.Fill=online ? Ink("#75FFD6") : Ink(accent);
        }
        string reading=p.HasValue ? p.Value.ToString() : (band ?? "—");
        if(padNumber.Text!=reading) {
            padNumber.Text=reading;
            padNumber.Foreground=Ink(band=="空" ? "#FF817D" : band=="低" ? "#FFCB70" : "#FAFCFF");
            padUnit.Visibility=p.HasValue ? Visibility.Visible : Visibility.Collapsed;
            padFill.Background=Gradient(p<=10 ? "#FF606C" : p<=20 ? "#FF9857" : "#38CDBA",accent,0);
            padFill.Width=band==null ? p.GetValueOrDefault()*2.16 : sample.Level.Value*72;
        }
        UpdateTitle();
    }
    void UpdateTitle() {
        string title=headphoneTitle+"  ·  黑武士4 "+padState.Text+
            (padUnit.Visibility==Visibility.Visible ? " "+padNumber.Text+"%" : padNumber.Text=="—" ? "" : " 电量"+padNumber.Text);
        if(Title!=title) Title=title;
    }

    async void RefreshPad() {
        if(pollingPad || closing) return;
        pollingPad=true;
        try {
            var result=await Task.Run(()=>Gamepad.Measure());
            if(!closing) PresentPad(result);
        } finally {pollingPad=false;}
    }
    void RefreshAll() { RefreshPad(); RefreshData(); RefreshDay(true); }

    internal Widget() {
        Title="耳机电量";
        WindowStyle=WindowStyle.None;
        ResizeMode=ResizeMode.NoResize;
        AllowsTransparency=true;
        Background=Brushes.Transparent;
        ShowInTaskbar=false;
        ShowActivated=false;
        Width=ContentWidth+18; Height=154;
        UseLayoutRounding=true;
        SnapsToDevicePixels=true;
        TextOptions.SetTextFormattingMode(this,TextFormattingMode.Ideal);
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
        TextOptions.SetTextHintingMode(this,TextHintingMode.Fixed);
        WindowStartupLocation=WindowStartupLocation.Manual;
        FontFamily=new FontFamily("Segoe UI, Microsoft YaHei UI");
        var layout=new Grid {Width=216,Height=60};
        var top=new Grid {Height=40,VerticalAlignment=VerticalAlignment.Top};
        buds.Width=50;buds.Height=33;
        buds.Margin=new Thickness(-5,0,0,0);
        buds.HorizontalAlignment=HorizontalAlignment.Left;
        buds.VerticalAlignment=VerticalAlignment.Center;
        buds.Source=EarbudArt.Render(400,true);
        RenderOptions.SetBitmapScalingMode(buds,BitmapScalingMode.HighQuality);
        top.Children.Add(buds);
        var text=new StackPanel {Margin=new Thickness(53,0,0,0),HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Center};
        text.Children.Add(name);
        var sub=new StackPanel {Orientation=Orientation.Horizontal,Margin=new Thickness(1,2,0,0)};
        sub.Children.Add(dot);sub.Children.Add(status);text.Children.Add(sub);
        top.Children.Add(text);
        var readout=new StackPanel {Orientation=Orientation.Horizontal,HorizontalAlignment=HorizontalAlignment.Right,VerticalAlignment=VerticalAlignment.Center};
        unit.Text="%";unit.Margin=new Thickness(2,9,0,0);
        readout.Children.Add(number);readout.Children.Add(unit);
        top.Children.Add(readout);
        layout.Children.Add(top);
        var meter=new Grid {Height=5,VerticalAlignment=VerticalAlignment.Bottom};
        meter.Children.Add(new Border {CornerRadius=new CornerRadius(3),Background=Ink("#C4EBF3F9")});
        meter.Children.Add(fill);
        layout.Children.Add(meter);
        // Keep all empty pixels clear. Shadows follow only the glyphs and meter.
        CreatePadRow();
        var devices=new StackPanel {Width=216,HorizontalAlignment=HorizontalAlignment.Right};
        devices.Children.Add(layout);
        devices.Children.Add(padRow);
        var rows=new Grid {Width=ContentWidth,Height=136};
        rows.Children.Add(CreateDayPanel());
        rows.Children.Add(devices);
        // Blur only the mask to avoid a hard duplicate at glyph edges. Keep the foreground
        // outside all effect surfaces, snapped to the physical pixel grid.
        var layers=new Grid {Width=ContentWidth,Height=136,Margin=new Thickness(9),SnapsToDevicePixels=true};
        // Reserve space for the icon overhang in whole pixels at 100/125/150% DPI.
        const double bleed=8;
        var shadow=new Rectangle {
            IsHitTestVisible=false,Margin=new Thickness(-bleed,0,0,0),
            Fill=Ink("#F307101C"),OpacityMask=new VisualBrush(rows) {AutoLayoutContent=false,Stretch=Stretch.Fill,
                ViewboxUnits=BrushMappingMode.Absolute,Viewbox=new Rect(-bleed,0,ContentWidth+bleed,136)},
            RenderTransform=new TranslateTransform(0,.8),
            Effect=new BlurEffect {Radius=4.5,RenderingBias=RenderingBias.Quality}
        };
        layers.Children.Add(shadow);
        layers.Children.Add(rows);
        Content=layers;
        var exit=new MenuItem {Header="退出",Padding=new Thickness(5,6,14,6)};
        exit.Click+=delegate {Close();};
        ContextMenu=new ContextMenu {FontSize=13,HasDropShadow=true};
        ContextMenu.Items.Add(exit);
        MouseLeftButtonDown+=delegate(object sender,MouseButtonEventArgs e) {
            if(e.ClickCount==2) RefreshAll();
            e.Handled=true;
        };
        SystemParameters.StaticPropertyChanged+=SettingsChanged;
        timer.Tick+=delegate {RefreshData();};
        padTimer.Tick+=delegate {RefreshPad();};
        minuteTimer.Tick+=delegate {RefreshDay();};
        weatherRetry.Tick+=delegate {weatherRetry.Stop();RefreshDay();};
        Closing+=delegate {closing=true;};
        Closed+=delegate {timer.Stop();padTimer.Stop();minuteTimer.Stop();weatherRetry.Stop();SystemParameters.StaticPropertyChanged-=SettingsChanged;};
        Present(null,"正在读取");
        PositionWidget();
    }

    void SettingsChanged(object sender,System.ComponentModel.PropertyChangedEventArgs e) {
        if(e.PropertyName=="WorkArea") Dispatcher.BeginInvoke(new Action(PositionWidget));
    }
    internal void PositionWidget() {
        var area=SystemParameters.WorkArea;
        double x=area.Right-Width-11,y=area.Top+7;
        if(double.IsNaN(Left) || Math.Abs(Left-x)>.75) Left=x;
        if(double.IsNaN(Top) || Math.Abs(Top-y)>.75) Top=y;
    }

    internal void Present(AudioDevices.Headset item,string message) {
        int? p=item==null ? null : item.Battery;
        string label=item==null ? "蓝牙耳机" : item.Name;
        if(name.Text!=label) name.Text=label;
        string connection=item==null ? message : !p.HasValue ? "未上报电量" : p<=20 ? "电量低" : "已连接";
        if(status.Text!=connection) {
            status.Text=connection;
            buds.Opacity=item==null ? .7 : 1;
        }
        string reading=p.HasValue ? p.Value.ToString() : "—";
        if(number.Text!=reading) {
            name.MaxWidth=p==100 ? 88 : (p.HasValue ? 102 : 116);
            number.Text=reading;
            unit.Visibility=p.HasValue ? Visibility.Visible : Visibility.Collapsed;
            fill.Width=p.GetValueOrDefault()*2.16;
        }
        string accent=!p.HasValue ? "#E4EBF3" : p<=10 ? "#FF817D" : p<=20 ? "#FFCB70" : "#75FFD6";
        if(audioAccent!=accent) {
            audioAccent=accent;
            var tone=Ink(accent);
            dot.Fill=tone;
            status.Foreground=p<=20 ? tone : Ink("#FAFCFF");
            number.Foreground=p.HasValue ? Ink("#FAFCFF") : Ink("#E4EBF3");
            fill.Background=Gradient(p<=10 ? "#FF606C" : p<=20 ? "#FF9857" : "#38CDBA",accent,0);
        }
        string info=item==null ? message : item.Name+"  "+(p.HasValue ? number.Text+"%" : "未上报电量");
        headphoneTitle="耳机电量 · "+info; UpdateTitle();
    }

    internal void SetReadingEnabled(bool enabled) {
        if(closing || timer.IsEnabled==enabled) return;
        if(enabled) { timer.Start(); padTimer.Start(); RefreshPad(); RefreshData(); RefreshDay(); minuteTimer.Start(); }
        else { timer.Stop(); padTimer.Stop(); minuteTimer.Stop();weatherRetry.Stop(); }
    }

    async void RefreshData() {
        if(busy || closing) return;
        busy=true;
        try {
            var device=await Task.Run(()=>AudioDevices.Connected().FirstOrDefault());
            if(!closing) Present(device,"未连接");
        } catch(Exception) {
            if(closing) return;
            Present(null,"读取失败");
        } finally {busy=false;}
    }

    [STAThread]
    static void Main() {
        bool first;
        using(var instance=new System.Threading.Mutex(true,@"Local\HeadsetMeter.8DA6CA85",out first)) {
            if(!first) return;
            try {
                var app=new Application {ShutdownMode=ShutdownMode.OnMainWindowClose};
                var widget=new Widget();
                app.MainWindow=widget;
                using(var mode=new DesktopMode(widget)) app.Run();
            } finally {instance.ReleaseMutex();}
        }
    }
}
