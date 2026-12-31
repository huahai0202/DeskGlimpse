using System;
using System.Windows.Media.Effects;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using System.Windows.Threading;
using System.Threading.Tasks;

internal partial class Widget {
    // Background work uses committed values. The visual tree can render an unsaved copy.
    Preferences options,committed;
    XuanchengWeather draftWeather;
    int forecastRequest;
    bool PreviewingCity {get{return options.Coordinates!=committed.Coordinates||options.Weather&&!committed.Weather;}}
    XuanchengWeather DisplayedWeather {get{return PreviewingCity?draftWeather:weather;}}
    readonly Grid dayPanel=new Grid{Width=DayWidth}, rows=new Grid(), layers=new Grid(), host=new Grid();
    readonly StackPanel devices=new StackPanel{Width=DeviceWidth};
    Canvas timeRow;
    StackPanel weatherRow;
    readonly Rectangle shadow=new Rectangle {IsHitTestVisible=false,Margin=new Thickness(-8,0,0,0),
        RenderTransform=new TranslateTransform(0,.8),Effect=new BlurEffect{Radius=4.5,RenderingBias=RenderingBias.Quality}};
    Gamepad.Sample lastGame;
    AudioDevices.Headset lastAudio;
    string lastMessage;
    bool darkInk,toneBusy;
    DateTime toneCheck;
    string Fore {get{return darkInk?"#122537":"#FAFCFF";}}
    string Muted {get{return darkInk?"#324552":"#E4EBF3";}}
    string Low {get{return darkInk?"#8A4100":"#FFCB70";}}
    string Critical {get{return darkInk?"#AD172C":"#FF817D";}}
    const string NormalBattery="#75FFD6",NormalStart="#38CDBA";
    string NormalStatus {get{return darkInk?"#007664":NormalBattery;}}
    bool Animate { get {return options.Motion&&SystemParameters.ClientAreaAnimation&&timer.IsEnabled&&!closing;} }
    readonly DispatcherTimer frames=new DispatcherTimer(DispatcherPriority.Background) {Interval=TimeSpan.FromMilliseconds(100)};
    readonly ImageSource[] skyFrames=new ImageSource[60];
    int frameIndex;
    void Pulse(Path bolt){
        if(bolt.Visibility!=Visibility.Visible||!Animate){bolt.BeginAnimation(OpacityProperty,null);return;}
        var pulse=new DoubleAnimation(1,.35,TimeSpan.FromMilliseconds(750)){
            AutoReverse=true,RepeatBehavior=RepeatBehavior.Forever};
        Timeline.SetDesiredFrameRate(pulse,15);
        bolt.BeginAnimation(OpacityProperty,pulse);
    }
    void Connect(DeviceRow row, bool online) {
        if (row.Online == online) return;
        bool animateChange = row.Online.HasValue && Animate;
        row.Online = online;
        var image = row.Icon;
        double start = image.Opacity;
        double end = online ? 1 : row.OfflineOpacity;
        image.Opacity = end;
        if (!animateChange) return;
        image.BeginAnimation(OpacityProperty,new DoubleAnimation(start,end,TimeSpan.FromMilliseconds(370)){FillBehavior=FillBehavior.Stop});
        var move=new TranslateTransform();
        image.RenderTransform=move;
        move.BeginAnimation(TranslateTransform.YProperty,new DoubleAnimation(online?6:-3,0,TimeSpan.FromMilliseconds(410)){
            EasingFunction=new CubicEase{EasingMode=EasingMode.EaseOut},FillBehavior=FillBehavior.Stop});
    }
    void Meter(Border meter,double target){
        double from=meter.Width;
        meter.Width=target;
        if(!Animate||Double.IsNaN(from)||from==target){meter.BeginAnimation(WidthProperty,null);return;}
        meter.BeginAnimation(WidthProperty,new DoubleAnimation(from,target,TimeSpan.FromMilliseconds(480)){
            EasingFunction=new CubicEase{EasingMode=EasingMode.EaseOut},FillBehavior=FillBehavior.Stop});
    }
    void StartSky(XuanchengWeather.Sky sky){
        Array.Clear(skyFrames,0,skyFrames.Length);
        frameIndex=0;
        weatherIcon.Source=skyFrames[0]=DayArt.Weather(sky);
        SetMotion();
    }
    void SetMotion(){
        frames.IsEnabled=Animate&&options.Weather&&shownSky.HasValue&&shownSky!=XuanchengWeather.Sky.Unknown;
        if(!frames.IsEnabled&&skyFrames[0]!=null)weatherIcon.Source=skyFrames[0];
        Pulse(audioRow.Bolt);Pulse(padRow.Bolt);
        RefreshSignalView();
    }
    void Frame(object sender,EventArgs e){
        frameIndex=(frameIndex+1)%skyFrames.Length;
        var image=skyFrames[frameIndex];
        if(image==null)skyFrames[frameIndex]=image=DayArt.Weather(shownSky.Value,(double)frameIndex/skyFrames.Length);
        weatherIcon.Source=image;
    }

    void Palette(){
        if(settings!=null)settings.SetPreviewTone(darkInk);
        shadow.Fill=Ink(darkInk?"#CEFFFFFF":"#F307101C");
        foreach(var text in new[]{clockText,dateText,city,degrees})
            text.Foreground=Ink(darkInk ? Fore : text==dateText ? "#F5FAFF" : text==city ? "#F2F8FF" : "#FFFFFF");
        var track = Ink(darkInk ? "#75FFFFFF" : "#C4EBF3F9");
        var foreground = Ink(darkInk ? Fore : "#FFFFFF");
        padRow.ApplyPalette(track, foreground);
        audioRow.ApplyPalette(track, foreground);
        if(lastGame!=null)PresentPad(lastGame);
        Present(lastAudio,lastMessage);
        RangePalette();
        RefreshSignalView();
    }
    async void CheckTone(bool force){
        if(toneBusy||closing||options.Tone!="自动"||!timer.IsEnabled)return;
        if(!force&&DateTime.UtcNow<toneCheck)return;
        toneCheck=DateTime.UtcNow.AddMinutes(2);
        double sw=SystemParameters.PrimaryScreenWidth,sh=SystemParameters.PrimaryScreenHeight;
        var sample=new Rect(Left/sw,Top/sh,Width/sw,Math.Min(Height,180)/sh);
        toneBusy=true;
        bool light=await Task.Run(()=>Wallpaper.IsLight(sw/sh,sample));
        toneBusy=false;
        if(!closing&&options.Tone=="自动"&&darkInk!=light){darkInk=light;Palette();}
    }

    // The temperature labels extend below the center of the last meter into the bottom inset.
    readonly Grid mainView=new Grid();
    readonly StackPanel body=new StackPanel();
    RainNotice rain;
    readonly bool persistRain;
    Settings settings;
    void BuildDashboard(){
        devices.Children.Add(audioRow);devices.Children.Add(padRow);
        rows.Children.Add(dayPanel);rows.Children.Add(devices);
        layers.Children.Add(shadow);layers.Children.Add(rows);
        layers.VerticalAlignment=VerticalAlignment.Top;
        mainView.Children.Add(layers);
        body.Children.Add(mainView);
        body.Margin=new Thickness(9,9,9,1);
        host.Children.Add(body);
        Content=host;
        BuildRange();
        BuildSignals();
        BuildRainLine();
        frames.Tick+=Frame;
        Loaded+=delegate{
            if (committed.Weather && committed.Alerts) UpdateSummary(DisplayedWeather);
            if(!timer.IsEnabled&&committed.Weather&&committed.BackgroundWeather){
                RefreshDay();minuteTimer.Start();
            }
        };
    }
    void ArrangeDashboard(){
        bool left=options.Clock||options.Weather,right=options.Audio||options.Pad;
        double gap=options.Gap;
        double rowHeight=60, full=120+options.RowGap;
        double height=(options.Clock&&options.Weather||options.Audio&&options.Pad)?full:68;
        double width=(left?DayWidth:0)+(right?DeviceWidth:0)+(left&&right?gap:0);
        dayPanel.Visibility=left?Visibility.Visible:Visibility.Collapsed;
        devices.Visibility=right?Visibility.Visible:Visibility.Collapsed;
        timeRow.Visibility=options.Clock?Visibility.Visible:Visibility.Collapsed;
        weatherRow.Visibility=options.Weather?Visibility.Visible:Visibility.Collapsed;
        audioRow.Visibility=options.Audio?Visibility.Visible:Visibility.Collapsed;
        padRow.Visibility=options.Pad?Visibility.Visible:Visibility.Collapsed;
        dayPanel.HorizontalAlignment=options.Reverse?HorizontalAlignment.Right:HorizontalAlignment.Left;
        devices.HorizontalAlignment=options.Reverse?HorizontalAlignment.Left:HorizontalAlignment.Right;
        dayPanel.Height=options.Clock&&options.Weather?height:68;
        devices.Height=options.Audio&&options.Pad?full:rowHeight;
        devices.VerticalAlignment=VerticalAlignment.Center;
        int index=options.SwapDevices?1:0;
        if(devices.Children.IndexOf(audioRow)!=index){devices.Children.Remove(audioRow);devices.Children.Insert(index,audioRow);}
        audioRow.Margin=new Thickness(0,index==1&&options.Pad?options.RowGap:0,0,0);
        padRow.Margin=new Thickness(0,index==0&&options.Audio?options.RowGap:0,0,0);
        rows.Width=layers.Width=width;rows.Height=layers.Height=height;
        mainView.Width=width;mainView.Height=height+8;
        var mask=shadow.OpacityMask as VisualBrush;
        if(mask==null||mask.Viewbox.Width!=width+8||mask.Viewbox.Height!=height)
            shadow.OpacityMask=new VisualBrush(rows){AutoLayoutContent=false,Stretch=Stretch.Fill,
                ViewboxUnits=BrushMappingMode.Absolute,Viewbox=new Rect(-8,0,width+8,height)};
        body.Width=width;
        // Keep the rail centered under the weather even when columns swap or devices are hidden.
        rangeLine.HorizontalAlignment=right ? dayPanel.HorizontalAlignment : HorizontalAlignment.Center;
        dayPanel.VerticalAlignment=options.Weather&&!options.Clock ? VerticalAlignment.Bottom : VerticalAlignment.Center;
        double contentHeight=mainView.Height+LayoutSignals(width)+LayoutRainLine(width);
        var area=SystemParameters.WorkArea;
        double scale=Math.Min(options.Scale/100.0,Math.Min((area.Width-16)/(width+18),(area.Height-16)/(contentHeight+10)));
        scale=Math.Max(.45,scale);
        var transform=body.LayoutTransform as ScaleTransform;
        if(transform==null||transform.ScaleX!=scale)body.LayoutTransform=new ScaleTransform(scale,scale);
        Width=Math.Ceiling(width*scale)+18;
        Height=Math.Ceiling(contentHeight*scale)+10;
        PositionWidget();
    }

    void UpdateSummary(XuanchengWeather value){
        var now=DateTimeOffset.UtcNow;
        var cn=now.UtcDateTime.AddHours(8);
        int low=0,high=0;
        bool range=options.Weather&&options.Daily&&value!=null&&value.Fresh(now)&&value.TryRange(cn,out low,out high);
        ShowRange(range,low,high,value==null?0:value.Degrees);

        RefreshSignalView();
        // Rain alerts always follow saved settings, even while previewing another city.
        if(!IsLoaded||!committed.Weather||!committed.Alerts||weather==null||!weather.Fresh(now))return;
        string key;
        string notice=weather.Rain(cn,committed.Threshold,out key);
        if (rain.TryShow(key, notice, now.UtcDateTime)) UpdateRainLine();
    }

    void DismissRain() {
        rain.Dismiss();
        UpdateRainLine();
    }

    void UpdateRainLine() {
        if (persistRain) RainNoticeStore.Save(rain);
        ArrangeDashboard();
    }

    void ApplyPreferences(Preferences p){
        var old=committed;
        EndPreview();
        bool changedCity=!old.SameSource(p);
        options=committed=p;
        ResetSignals(old,p);
        if(changedCity){
            rain = new RainNotice(p.Coordinates);
            if (persistRain) RainNoticeStore.Save(rain);
            weather=null;forecastError=null;failures=0;weatherRetry.Stop();
            nextWeather=lastAttempt=DateTimeOffset.MinValue;
        }
        if(old.WeatherMinutes!=p.WeatherMinutes||old.Weather!=p.Weather||!old.SameForecast(p))
            nextWeather=lastAttempt=DateTimeOffset.MinValue;
        timer.Interval=TimeSpan.FromSeconds(p.HeadSeconds);
        padTimer.Interval=TimeSpan.FromSeconds(p.PadSeconds);
        if(!p.Weather||!p.BackgroundWeather&&!timer.IsEnabled)weatherRetry.Stop();
        RenderPreferences(p);
        minuteTimer.IsEnabled=timer.IsEnabled||(IsLoaded&&p.Weather&&p.BackgroundWeather);
        if(timer.IsEnabled)RefreshAll();
        else if(IsLoaded&&options.Weather&&options.BackgroundWeather)RefreshDay();
    }
    void RenderPreferences(Preferences p){
        options=p;
        FontFamily=new FontFamily(p.Font=="Segoe UI" ? "Segoe UI, Microsoft YaHei UI" : p.Font+", Segoe UI, Microsoft YaHei UI");
        if(p.Tone!="自动")darkInk=p.Tone=="深色";
        Palette();
        PresentWeather(DisplayedWeather);
        SetMotion();ArrangeDashboard();CheckTone(true);
    }
    void EndPreview(){
        forecastRequest++;
        draftWeather=null;
    }
    async void PreviewForecast(Preferences p){
        int version=++forecastRequest;
        await Task.Delay(280);
        if(closing||version!=forecastRequest)return;
        XuanchengWeather result=null;
        try{result=await Task.Run(()=>XuanchengWeather.Fetch(p,false));}
        catch(Exception){ /* A preview failure must not affect the regular retry timer. */ }
        if(closing||version!=forecastRequest)return;
        draftWeather=result;
        PresentWeather(result);
    }
    void PreviewPreferences(Preferences p){
        if(closing)return;
        bool location=options.Coordinates!=p.Coordinates||options.Weather!=p.Weather;
        bool showAudio=!options.Audio&&p.Audio,showPad=!options.Pad&&p.Pad;
        if(location){forecastRequest++;draftWeather=null;}
        RenderPreferences(p);
        if(location&&p.Weather&&PreviewingCity)PreviewForecast(p);
        if(timer.IsEnabled){
            if(showAudio)RefreshData();
            if(showPad)RefreshPad();
        }
    }
    void OpenSettings(){
        if(settings!=null){
            if(settings.WindowState==WindowState.Minimized)settings.WindowState=WindowState.Normal;
            settings.Activate();return;
        }
        var dialog=CreateSettings();
        var area=SystemParameters.WorkArea;
        // Leave room at the upper right for the live widget, even at larger scales.
        dialog.WindowStartupLocation=WindowStartupLocation.Manual;
        dialog.Left=Math.Max(area.Left+8,Math.Min(area.Left+(area.Width-dialog.Width)/2,
            area.Right-Math.Max(Width,Math.Min(690,Width*1.35))-dialog.Width-26));
        dialog.Top=area.Top+(area.Height-dialog.Height)/2;
        dialog.Show();dialog.Activate();
    }
    Settings CreateSettings(){
        bool wasDark=darkInk;
        var dialog=new Settings(committed.Copy(),ApplyPreferences,PreviewPreferences,host);
        dialog.SetPreviewTone(darkInk);
        settings=dialog;
        UpdateWeatherStatus();
        dialog.Closed+=delegate {
            settings=null;
            if(closing||options==committed)return;
            EndPreview();
            darkInk=wasDark;
            RenderPreferences(committed);
        };
        return dialog;
    }
    void StopDashboard(){
        frames.Stop();
        if(settings!=null)settings.Close();
        if(details!=null)details.Close();
    }
}
