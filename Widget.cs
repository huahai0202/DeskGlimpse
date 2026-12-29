using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;
using System.Threading.Tasks;
using System.Reflection;
using System.Globalization;

[assembly: AssemblyTitle("DeskGlimpse")]
[assembly: AssemblyProduct("DeskGlimpse")]
[assembly: AssemblyDescription("时间、天气、蓝牙耳机与飞智手柄电量")]
[assembly: AssemblyVersion("3.5.6.0")]

internal partial class Widget : Window {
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
    readonly DispatcherTimer timer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(15)};
    bool busy,closing;

    readonly DispatcherTimer padTimer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(5)};
    bool pollingPad;
    string headphoneTitle="耳机电量";

    const double DayWidth=144;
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
        // A horizontal StackPanel measures its children with unbounded width.
        // Reserve the full icon and a rounding margin before measuring either label.
        const double iconSize=46, gap=9;
        weatherIcon.Width=weatherIcon.Height=iconSize;
        row.Children.Add(weatherIcon);
        var text=new StackPanel {MinWidth=54,MaxWidth=DayWidth-iconSize-gap-2,
            Margin=new Thickness(gap,-3,0,0),VerticalAlignment=VerticalAlignment.Center};
        degrees.SmallSuffixLength=2;
        degrees.MinFitSize=21;
        city.MinFitSize=10;
        degrees.HorizontalAlignment=city.HorizontalAlignment=HorizontalAlignment.Center;
        city.Margin=new Thickness(0,-1,0,0);
        text.Children.Add(degrees);
        text.Children.Add(city);
        row.Children.Add(text);
        return row;
    }
    Grid CreateDayPanel() {
        // Center both rows within the same column, leaving the device gutter outside it.
        var left=dayPanel;
        timeRow=new Canvas {Height=68,VerticalAlignment=VerticalAlignment.Top};
        clockText.HorizontalAlignment=dateText.HorizontalAlignment=HorizontalAlignment.Center;
        var timeLine=new Grid {Width=DayWidth,Height=60};
        var dateLine=new Grid {Width=DayWidth,Height=22};
        timeLine.Children.Add(clockText);
        dateLine.Children.Add(dateText);
        Canvas.SetTop(timeLine,-11);
        Canvas.SetTop(dateLine,41);
        timeRow.Children.Add(timeLine);
        timeRow.Children.Add(dateLine);
        weatherRow=CreateWeatherRow();
        System.Windows.Automation.AutomationProperties.SetHelpText(weatherRow,
            "和风天气 · 北京时间");
        left.Children.Add(timeRow);
        left.Children.Add(weatherRow);
        UpdateClock(DateTime.Now);
        weather=XuanchengWeather.Cached(options);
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
            StartSky(sky);
        }
        string t=(value==null ? "—" : value.Degrees.ToString(CultureInfo.InvariantCulture))+"°C";
        string label=options.City;
        if(value!=null&&!String.IsNullOrEmpty(value.Description)){
            string gap=label.Length+value.Description.Length>4?"·":"  ·  ";
            label+=gap+value.Description;
        }
        if(value==null&&!options.Configured) label=options.City+" · 待设置";
        if(degrees.Text!=t)degrees.Text=t;
        if(city.Text!=label)city.Text=label;
        UpdateSummary(value);
        UpdateWeatherStatus();
    }
    internal static TimeSpan RetryDelay(int failures) {
        return TimeSpan.FromSeconds(failures==1 ? 3 : failures==2 ? 10 :
            failures==3 ? 30 : failures==4 ? 60 : 120);
    }
    void ScheduleRetry() {
        weatherRetry.Stop();
        if(!committed.Configured||(!timer.IsEnabled&&!committed.BackgroundWeather) || !committed.Weather || failures==0 || closing)return;
        var wait=nextWeather-DateTimeOffset.UtcNow;
        weatherRetry.Interval=wait>TimeSpan.Zero ? wait : TimeSpan.FromMilliseconds(100);
        weatherRetry.Start();
    }
    async void RefreshDay(bool manual=false) {
        if(closing)return;
        UpdateClock(DateTime.Now);
        if(!committed.Weather||!committed.Configured)return;
        RefreshSignals(manual);
        var now=DateTimeOffset.UtcNow;
        if(weather!=null && !weather.Fresh(now)) {
            weather=null;
            PresentWeather(DisplayedWeather);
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
        if(!PreviewingCity&&weather==null && failures==0)city.Text=committed.City+"  ·  获取中";
        var requested = committed;
        var previous = manual ? null : weather;
        string error = null;
        XuanchengWeather read = null;
        try {
            read = await Task.Run(() => XuanchengWeather.Fetch(requested,true,previous));
        } catch (WeatherError ex) {
            error=ex.Message;
        } catch (Exception ex) {
            System.Diagnostics.Trace.TraceWarning("Forecast: {0}", ex.GetType().Name);
        } finally {
            fetching = false;
        }
        if (requested.SameSource(committed)) forecastError = error;
        CompleteForecast(requested, read, DateTimeOffset.UtcNow);
    }

    void CompleteForecast(Preferences requested, XuanchengWeather read, DateTimeOffset now) {
        if (closing || !committed.Weather) return;
        // Ignore replies for a previous city, credential or forecast selection.
        if (!requested.SameForecast(committed)) {
            if (timer.IsEnabled || committed.BackgroundWeather) RefreshDay();
            return;
        }
        if (read != null && read.Fresh(now)) {
            weather = read;
            failures = 0;
            forecastError=null;
            nextWeather = now.AddMinutes(committed.MinuteForecast ? 5 : committed.WeatherMinutes);
            if(committed.MinuteForecast) {
                var due=weather.Updated.AddMinutes(committed.WeatherMinutes);
                if(due>now && due<nextWeather)nextWeather=due;
            }
            PresentWeather(DisplayedWeather);
            return;
        }

        if (weather == null || !weather.Fresh(now)) {
            weather = null;
            if (!PreviewingCity) {
                PresentWeather(null);
                city.Text = committed.City + "  ·  重试中";
            }
        }
        UpdateWeatherStatus();
        nextWeather = now + RetryDelay(++failures);
        if(forecastError!=null){
            nextWeather=now.AddMinutes(5);
            if (weather==null && !PreviewingCity) city.Text=committed.City+" · 检查设置";
        }
        ScheduleRetry();
    }

    async void RefreshPad() {
        if(!options.Pad || pollingPad || closing) return;
        pollingPad = true;
        Gamepad.Sample result;
        try {
            result = await Task.Run(() => Gamepad.Measure());
        } catch (Exception ex) {
            System.Diagnostics.Trace.TraceWarning("Gamepad: {0}", ex.Message);
            result = new Gamepad.Sample(Gamepad.State.Unknown);
        } finally {
            pollingPad = false;
        }
        if (!closing && options.Pad) PresentPad(result);
    }
    void RefreshAll() { RefreshPad(); RefreshData(); RefreshDay(true); }

    internal Widget() : this(Preferences.Load(), true) {}

    internal Widget(Preferences initial, bool persistRain = false) {
        this.persistRain = persistRain;
        rain = persistRain ? RainNoticeStore.Load(initial.Coordinates) : new RainNotice(initial.Coordinates);
        committed=options=initial;
        Title="DeskGlimpse";
        WindowStyle=WindowStyle.None;
        ResizeMode=ResizeMode.NoResize;
        AllowsTransparency=true;
        Background=Brushes.Transparent;
        ShowInTaskbar=false;
        ShowActivated=false;
        Width=414; Height=154;
        UseLayoutRounding=true;
        SnapsToDevicePixels=true;
        TextOptions.SetTextFormattingMode(this,TextFormattingMode.Ideal);
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
        TextOptions.SetTextHintingMode(this,TextHintingMode.Fixed);
        WindowStartupLocation=WindowStartupLocation.Manual;
        FontFamily=new FontFamily("Segoe UI, Microsoft YaHei UI");
        audioRow = new DeviceRow(EarbudArt.Render(400, true), 33, .7);
        padRow = new DeviceRow(VaderArt.Render(400, true), 35, .66);
        padRow.TitleText.Text = "黑武士4";
        PresentPad(new Gamepad.Sample(Gamepad.State.Checking));
        CreateDayPanel();
        BuildDashboard();
        var configure=new MenuItem {Header="设置",Padding=new Thickness(6,5,20,5)};
        var exit=new MenuItem {Header="退出",Padding=configure.Padding};
        configure.Click+=delegate {
            ContextMenu.IsOpen=false;
            Dispatcher.BeginInvoke(new Action(delegate {if(!closing)OpenSettings();}));
        };
        exit.Click+=delegate {Close();};
        ContextMenu=new ContextMenu {FontSize=13,HasDropShadow=true};
        ContextMenu.Items.Add(configure);
        ContextMenu.Items.Add(exit);
        MouseLeftButtonDown+=delegate(object sender,MouseButtonEventArgs e) {
            if(e.ClickCount==2)RefreshAll();
            e.Handled=true;
        };
        SystemParameters.StaticPropertyChanged+=SettingsChanged;
        timer.Tick+=delegate {RefreshData();};
        padTimer.Tick+=delegate {RefreshPad();};
        minuteTimer.Tick+=delegate {CheckTone(false);RefreshDay();UpdateSummary(DisplayedWeather);};
        weatherRetry.Tick+=delegate {weatherRetry.Stop();RefreshDay();};
        Closing+=delegate {closing=true;StopDashboard();};
        Closed+=delegate {timer.Stop();padTimer.Stop();minuteTimer.Stop();weatherRetry.Stop();SystemParameters.StaticPropertyChanged-=SettingsChanged;};
        Present(null,"正在读取");
        ApplyPreferences(options);
        PositionWidget();
    }

    void SettingsChanged(object sender,System.ComponentModel.PropertyChangedEventArgs e) {
        if(e.PropertyName=="WorkArea"||e.PropertyName=="DesktopWallpaper"||e.PropertyName=="ClientAreaAnimation")
            Dispatcher.BeginInvoke(new Action(delegate {if(!closing){ArrangeDashboard();CheckTone(true);SetMotion();}}));
    }
    internal void PositionWidget() {
        var area=SystemParameters.WorkArea;
        double x=area.Right-Width-11,y=area.Top+7;
        if(double.IsNaN(Left) || Math.Abs(Left-x)>.75) Left=x;
        if(double.IsNaN(Top) || Math.Abs(Top-y)>.75) Top=y;
    }

    internal void SetReadingEnabled(bool enabled) {
        if(closing || timer.IsEnabled==enabled) return;
        if(enabled) { timer.Start();CheckTone(true); padTimer.Start(); RefreshPad(); RefreshData(); RefreshDay(); minuteTimer.Start(); }
        else { timer.Stop(); padTimer.Stop(); minuteTimer.IsEnabled=committed.Weather&&committed.BackgroundWeather;if(!minuteTimer.IsEnabled)weatherRetry.Stop(); }
        SetMotion();
    }

    async void RefreshData() {
        if(!options.Audio || busy || closing) return;
        busy = true;
        AudioDevices.Headset device = null;
        string message = "未连接";
        try {
            device = await Task.Run(delegate {
                var selected = AudioDevices.Connected().FirstOrDefault();
                if (selected != null) selected.Charging = AudioDevices.IsCharging(selected);
                return selected;
            });
        } catch (Exception ex) {
            System.Diagnostics.Trace.TraceWarning("Headset: {0}", ex.Message);
            message = "读取失败";
        } finally {
            busy = false;
        }
        if (!closing && options.Audio) Present(device, message);
    }

    [STAThread]
    static void Main() {
        bool first;
        // Share the mutex with pre-rename versions to avoid duplicate widgets.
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
