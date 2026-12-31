using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using System.Reflection;
using System.IO;
using System.Text;
using System.Runtime.Serialization.Json;
using System.Linq;

class FeatureTests {
    static T Field<T>(object w,string field){
        return (T)w.GetType().GetField(field,BindingFlags.Instance|BindingFlags.NonPublic).GetValue(w);
    }
    static void Invoke(object w,string method,params object[] args){
        w.GetType().GetMethod(method,BindingFlags.Instance|BindingFlags.NonPublic).Invoke(w,args);
    }
    static void Check(bool ok,string name){if(!ok)throw new Exception(name);}
    static System.Collections.Generic.IEnumerable<T> Find<T>(DependencyObject parent) where T:DependencyObject{
        for(int i=0;i<VisualTreeHelper.GetChildrenCount(parent);i++){
            var child=VisualTreeHelper.GetChild(parent,i);
            if(child is T)yield return (T)child;
            foreach(var item in Find<T>(child))yield return item;
        }
    }
    static Settings OpenPreview(Widget w){
        var method=typeof(Widget).GetMethod("CreateSettings",BindingFlags.Instance|BindingFlags.NonPublic);
        var dialog=(Settings)method.Invoke(w,null);
        dialog.ShowActivated=false;dialog.ShowInTaskbar=false;dialog.Opacity=0;
        dialog.Show();Pump(80);
        return dialog;
    }
    static void CheckLivePreview(Widget w){
        var original=Field<Preferences>(w,"committed");
        var width=w.Width;
        var dialog=OpenPreview(w);
        var tabs=Field<TabControl>(dialog,"tabs");
        var scale=Find<TextBox>(tabs).First();
        scale.Text="13";Pump(120);
        Check(Math.Abs(w.Width-width)<1,"Partial input does not resize");
        scale.Text="135";
        Find<RadioButton>(tabs).Single(b=>Object.Equals(b.Content,"浅色")).IsChecked=true;
        Pump(170);
        Check(w.Width>width+30&&!Field<bool>(w,"darkInk"),"Live scale and tone");
        Check(original.Scale==115&&original.Tone=="深色","Draft isolation");
        tabs.SelectedIndex=1;Pump(50);
        Find<CheckBox>(tabs).First().IsChecked=true;Pump(150);
        Check(Field<Canvas>(w,"timeRow").IsVisible,"Module preview");
        Find<Button>(dialog).First(b=>Object.Equals(b.Content,"取消")).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        Pump(140);
        Check(Field<Preferences>(w,"options")==original&&Math.Abs(w.Width-width)<1&&Field<bool>(w,"darkInk"),"Cancel restores original view");
        Check(!Field<Canvas>(w,"timeRow").IsVisible,"Cancel restores visibility");
        dialog=OpenPreview(w);tabs=Field<TabControl>(dialog,"tabs");
        scale=Find<TextBox>(tabs).First();
        scale.Text="125";Pump(150);
        var area=original.Copy();area.City="广州";area.Lat=23.1;area.Lon=113.2;
        var previousWeather=Field<XuanchengWeather>(w,"weather");
        w.Dispatcher.Invoke(new Action(delegate{Invoke(w,"PreviewPreferences",area);}));
        Check(Field<SmoothText>(w,"city").Text.Contains("广州")&&Field<XuanchengWeather>(w,"weather")==previousWeather,"Separate preview weather");
        scale.Text="130";dialog.Close();Pump(330);
        Check(Field<XuanchengWeather>(w,"weather")==previousWeather&&Field<SmoothText>(w,"city").Text.Contains(original.City),"Restore city after cancel");
        Check(Field<Preferences>(w,"options")==original&&Math.Abs(w.Width-width)<1,"Window close cancels pending and visible edits");
        dialog=OpenPreview(w);
        var keep=original.Copy();keep.Scale=120;
        Invoke(w,"PreviewPreferences",keep.Copy());
        Field<Action<Preferences>>(dialog,"apply")(keep);
        dialog.Close();Pump(120);
        Check(Field<Preferences>(w,"options")==keep&&Field<Preferences>(w,"committed")==keep,"Apply persists after closing");
        Console.WriteLine("Live preview, pending edits, cancel, close, and commit passed");
    }
    static void TestSettings(Settings window,TabControl tabs){
        var draft=Field<Preferences>(window,"p");
        var edits=Field<System.Collections.Generic.List<Action>>(window,"edits");
        Action collect=delegate{foreach(var edit in edits)edit();draft.Validate();};
        Action<int> page=index=>{Console.WriteLine("Testing settings page "+index);tabs.SelectedIndex=index;Pump(50);};
        page(0);
        var scale=Find<TextBox>(tabs).First();
        scale.Text="999";
        bool invalid=false;
        try{collect();}catch(ArgumentException){invalid=true;}
        Check(invalid,"Reject invalid scale");
        scale.Text="125";collect();Check(draft.Scale==125,"Scale input");
        Pump(50);page(1);
        var boxes=Find<CheckBox>(tabs).ToArray();
        Check(boxes.Length==4,"All switches");
        var refresh=Find<TextBox>(tabs).First();
        boxes[2].IsChecked=false;Check(!refresh.IsEnabled,"Disable hidden device refresh");
        boxes[2].IsChecked=true;
        page(2);
        var query=Find<TextBox>(tabs).First(b=>System.Windows.Automation.AutomationProperties.GetName(b)=="城市名或坐标");
        query.Text="广州,23.1,113.2";
        window.Dispatcher.BeginInvoke(new Action(delegate{Find<Button>(tabs).First(b=>Object.Equals(b.Content,"搜索")).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));}));
        for(int i=0;i<30&&!Find<ComboBox>(tabs).Any(b=>b.IsVisible);i++)Pump(25);
        collect();Check(draft.City=="广州"&&draft.Lat==23.1,"City result saved to draft");
    }
    static void CheckRangeLayout(Widget w){
        Pump(70);
        var range=Field<Grid>(w,"rangeLine");
        var weather=Field<StackPanel>(w,"weatherRow");
        Func<FrameworkElement,Rect> bounds=el=>el.TransformToAncestor(w).TransformBounds(new Rect(el.RenderSize));
        Rect forecast=bounds(range),city=bounds(weather);
        Check(range.IsVisible&&Math.Abs((forecast.Left+forecast.Right-city.Left-city.Right)/2)<1.1,"Centered weather range");
        Check(forecast.Top>=city.Bottom-1&&forecast.Top-city.Bottom<5,"Directly below weather");
        Check(forecast.Bottom<=w.ActualHeight+1,"No temperature clipping");
        var devices=Field<StackPanel>(w,"devices");
        if(devices.IsVisible&&devices.ActualHeight>100){
            var last=(Grid)devices.Children[1];
            var meter=bounds(last.Children.OfType<Grid>().Last());
            Check(Math.Abs((meter.Top+meter.Bottom-forecast.Top-forecast.Bottom)/2)<1.5,"Equal meter baseline");
        }
    }
    static void Pump(int ms){
        var frame=new DispatcherFrame();
        var timer=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(ms)};
        timer.Tick+=delegate{timer.Stop();frame.Continue=false;};timer.Start();Dispatcher.PushFrame(frame);
    }
    static XuanchengWeather Forecast(int code){
        string data=@"{""validTime"":""2026-12-28T23:30+08:00"",""temperature"":{""value"":-1.5},""condition"":{""code"":""#"",""text"":""强阵雨""},
""days"":[{""forecastStartTime"":""2026-12-27T16:00Z"",""temperatureMin"":{""value"":-3.5},""temperatureMax"":{""value"":12.5}},
{""forecastStartTime"":""2026-12-28T16:00Z"",""temperatureMin"":{""value"":-7},""temperatureMax"":{""value"":13}}],
""hours"":[{""forecastTime"":""2026-12-28T15:00Z"",""precipitation"":{""type"":""snow"",""probability"":0.9}},
{""forecastTime"":""2026-12-28T16:00Z"",""precipitation"":{""type"":""rain"",""probability"":0.65}}]}";
        using(var m=new MemoryStream(Encoding.UTF8.GetBytes(data.Replace("#",code.ToString()))))return XuanchengWeather.Parse(m);
    }
    static void CheckRainNotice(Widget w,Preferences p){
        double height=w.Height,width=w.Width;
        p.Alerts=true;
        var line=Field<Grid>(w,"rainLine");
        var now=DateTime.UtcNow.AddHours(8);
        var end=now.Date.AddHours(now.Hour+2);
        string json="{\"validTime\":\""+now.ToString("yyyy-MM-ddTHH:mm")+"+08:00\","+
            "\"temperature\":{\"value\":9},\"condition\":{\"code\":\"101\",\"text\":\"多云\"},\"hours\":[{\"forecastTime\":\""+
            end.AddHours(-1).ToString("yyyy-MM-ddTHH:mm")+"+08:00\",\"precipitation\":{\"type\":\"rain\",\"probability\":0.8}}]}";
        var weather=typeof(Widget).GetField("weather",BindingFlags.Instance|BindingFlags.NonPublic);
        var original=weather.GetValue(w);
        XuanchengWeather rain;
        using(var stream=new MemoryStream(Encoding.UTF8.GetBytes(json)))rain=XuanchengWeather.Parse(stream);
        var requested=p.Copy();
        requested.Font="Arial";
        Invoke(w,"CompleteForecast",requested,rain,DateTimeOffset.UtcNow);
        Check(weather.GetValue(w)==rain,"Keep a forecast across unrelated preference edits");
        Pump(80);
        Check(line.IsVisible&&w.Height>height&&w.Width==width&&
            Field<TextBlock>(w,"rainText").Text.Contains("80%"),"Rain within the widget");
        Check(line.TranslatePoint(new Point(),w).Y>=height-1,"Rain below the device rows");
        var pending=Field<RainNotice>(w,"rain").Message;
        weather.SetValue(w,null);Invoke(w,"UpdateSummary",(object)null);
        Check(line.IsVisible&&pending==Field<RainNotice>(w,"rain").Message,"No timeout on missing data");
        var alt=p.Copy();alt.Audio=alt.Pad=false;
        Invoke(w,"RenderPreferences",alt);Pump(50);
        Check(line.IsVisible&&w.Width<width&&line.Height>30,"Narrow alert");
        alt.Alerts=false;Invoke(w,"RenderPreferences",alt);
        Check(!line.IsVisible,"Hide pending alert in disabled preview");
        Invoke(w,"RenderPreferences",p);Pump(50);
        Check(line.IsVisible,"Cancel restores pending reminder");
        var click=new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice,0,System.Windows.Input.MouseButton.Left){
            RoutedEvent=System.Windows.Input.Mouse.MouseDownEvent
        };
        Field<TextBlock>(w,"rainText").RaiseEvent(click);Pump(50);
        Check(click.Handled&&!line.IsVisible&&Math.Abs(w.Height-height)<1,"Click dismisses and restores height");
        weather.SetValue(w,rain);Invoke(w,"UpdateSummary",rain);
        Check(!line.IsVisible,"Same rain not repeated");
        p.Alerts=false;
        requested.Lat=10;
        Invoke(w,"CompleteForecast",requested,null,DateTimeOffset.UtcNow);
        Check(weather.GetValue(w)==rain&&Field<int>(w,"failures")==0,"Ignore previous location");
        weather.SetValue(w,original);
        Console.WriteLine("Inline rain, narrow layout, preview, click and deduplication passed");
    }
    static void CheckWeatherWidth(Widget w,Preferences original){
        var day=Field<Grid>(w,"dayPanel");
        var icon=Field<Image>(w,"weatherIcon");
        var city=Field<SmoothText>(w,"city");
        var format=typeof(SmoothText).GetMethod("Format",BindingFlags.Instance|BindingFlags.NonPublic);
        foreach(string font in new[]{"Maple Mono NF CN","Segoe UI","Microsoft YaHei UI"}){
            foreach(int scale in new[]{70,100,125,160}){
                var p=original.Copy();
                p.Font=font;p.Scale=scale;p.Reverse=scale==125;
                Invoke(w,"RenderPreferences",p);
                string data=@"{""validTime"":""2026-12-29T11:00+08:00"",""temperature"":{""value"":6},""condition"":{""code"":""101"",""text"":""晴间多云""}}";
                using(var stream=new MemoryStream(Encoding.UTF8.GetBytes(data)))
                    w.PresentWeather(XuanchengWeather.Parse(stream));
                w.UpdateLayout();
                var run=(FormattedText)format.Invoke(city,new object[]{city.ActualWidth});
                Check(city.Text.Contains("晴间多云")&&run.MaxTextWidth==0,"Untrimmed weather at "+scale+" "+font);
                foreach(string label in new[]{city.Text,"呼和浩特市 · 雷阵雨伴有冰雹"}){
                    city.Text=label;w.UpdateLayout();
                    var bounds=icon.TransformToAncestor(day).TransformBounds(new Rect(icon.RenderSize));
                    var words=city.TransformToAncestor(day).TransformBounds(new Rect(city.RenderSize));
                    Check(bounds.Left>=-.1&&bounds.Width>=45&&words.Right<=day.ActualWidth+.1&&bounds.Right<words.Left,
                        "Weather row within panel at "+scale+" "+font);
                }
            }
        }
        Invoke(w,"RenderPreferences",original);
        w.UpdateLayout();
    }
    [STAThread] static int Main(){
        try{
            var app=new Application{ShutdownMode=ShutdownMode.OnExplicitShutdown};
            DateTime now=new DateTime(2026,12,28,23,30,0);
            var f=Forecast(301);
            string key;
            int low,high;
            Check(f.TryRange(now,out low,out high)&&low==-4&&high==13,"High/low date");
            Check(f.TryRange(now.AddHours(1),out low,out high)&&low==-7&&high==13,"Next day range");
            Check(!f.TryRange(now.AddDays(2),out low,out high),"Missing date");
            Check(f.Rain(now,60,out key)=="12月29日 00时降雨概率 65%"&&f.Rain(now,70,out key)=="","Hourly threshold / snow filter");
            Check(f.Icon==XuanchengWeather.Sky.Downpour&&Forecast(304).Icon==XuanchengWeather.Sky.Hail,"QWeather icons");
            foreach(XuanchengWeather.Sky icon in Enum.GetValues(typeof(XuanchengWeather.Sky)))
                for(int i=0;i<60;i+=5)Check(DayArt.Weather(icon,i/60.0).IsFrozen,"Frames");
            var o=new Preferences();
            using(var ms=new MemoryStream()){
                var serializer=new DataContractJsonSerializer(typeof(Preferences));
                serializer.WriteObject(ms,o);ms.Position=0;
                var copy=(Preferences)serializer.ReadObject(ms);copy.Validate();Check(copy.Motion&&copy.Threshold==60,"Round trip");
            }
            Check(Place.Search("宣州,30.94,118.74")[0].Lat==30.94,"Manual coordinates");
            Console.WriteLine("Weather and preferences passed");
            var layout=new Widget(o.Copy()){Opacity=0};
            layout.Show();
            CheckWeatherWidth(layout,o);
            layout.Close();
            var w=new Widget(o){Opacity=0};
            o.Alerts=false;
            Check(w.Width==414&&w.Height==154,"Classic dimensions");
            w.Show();
            Pump(100);
            CheckRainNotice(w,o);
            double h=w.Height;
            Check(o.Tone=="浅色"&&!Field<bool>(w,"darkInk"),"Classic palette");
            Console.WriteLine("Shown size {0} x {1}",w.Width,h);
            Check(((SolidColorBrush)Field<SmoothText>(w,"clockText").Foreground).Color==Colors.White,"White clock");
            var originalShadow=Field<System.Windows.Shapes.Rectangle>(w,"shadow").OpacityMask;
            var click=new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice,0,System.Windows.Input.MouseButton.Left){
                RoutedEvent=System.Windows.Input.Mouse.MouseDownEvent
            };
            Field<SmoothText>(w,"dateText").RaiseEvent(click);
            Pump(600);
            Check(w.Height==h&&Field<SmoothText>(w,"dateText").Text.Length>0,"Date remains visible without extra rows");
            Invoke(w,"ShowRange",true,-3,12,4);
            var marker=Field<System.Windows.Shapes.Ellipse>(w,"marker");
            CheckRangeLayout(w);
            double railWidth=((Canvas)marker.Parent).Width;
            Check(Math.Abs(Canvas.GetLeft(marker)+marker.Width/2-railWidth*7.0/15)<.01,"Current temperature position");
            Invoke(w,"ShowRange",true,6,6,6);
            Check(Canvas.GetLeft(marker)==(railWidth-marker.Width)/2,"Same temperature");
            Invoke(w,"ShowRange",false,0,0,0);
            Check(!Field<Grid>(w,"rangeLine").IsVisible,"Hide missing range");
            Check(originalShadow==Field<System.Windows.Shapes.Rectangle>(w,"shadow").OpacityMask,"No shadow rebuild");
            Invoke(w,"ShowRange",true,-3,12,4);
            CheckRangeLayout(w);
            Check(Math.Abs(w.Height-h)<.01,"Temperature needs no third row");
            var railClick=new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice,0,System.Windows.Input.MouseButton.Left){
                RoutedEvent=System.Windows.Input.Mouse.MouseDownEvent
            };
            Field<Grid>(w,"rangeLine").RaiseEvent(railClick);Pump(60);
            Check(Math.Abs(w.Height-h)<.01,"Temperature click does not expand the widget");
            var reversed=o.Copy();reversed.Reverse=true;reversed.Scale=115;reversed.Gap=52;
            Invoke(w,"ApplyPreferences",reversed);
            Invoke(w,"ShowRange",true,-18,-2,-10);
            CheckRangeLayout(w);
            var single=reversed.Copy();single.Audio=single.Pad=false;
            Invoke(w,"ApplyPreferences",single);
            Invoke(w,"ShowRange",true,1,6,2);
            CheckRangeLayout(w);
            Invoke(w,"ApplyPreferences",o);Pump(80);
            var dummy=new AudioDevices.Headset{Name="Headset",Battery=70};
            w.Present(dummy,null);
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected,40){Charging=true});
            var bolt=w.padRow.Bolt;
            Check(bolt.Visibility==Visibility.Visible&&w.padRow.Status.Text=="充电中","Charge");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Offline));
            Check(bolt.Visibility==Visibility.Collapsed,"No spurious charge");
            var timer=Field<DispatcherTimer>(w,"timer");timer.Start();
            w.PresentWeather(f);
            var iconImage=Field<Image>(w,"weatherIcon");
            var wired=new Gamepad.Sample(Gamepad.State.Connected,80){VendorXbox=true,ExternalPower=true};
            w.PresentPad(wired);
            Check(bolt.Visibility==Visibility.Visible&&w.padRow.Status.Text=="充电中","Cable status");
            var padDot=w.padRow.Dot;
            var padState=w.padRow.Status;
            Check(padDot.Visibility==Visibility.Collapsed&&padDot.Parent==bolt.Parent,"Replace pad dot");
            w.UpdateLayout();
            Point wiredText=padState.TranslatePoint(new Point(),w);
            var padValue=w.padRow.Number;
            Check(wiredText.X+padState.ActualWidth<padValue.TranslatePoint(new Point(),w).X,"Charging label clears percent");
            var controller=w.padRow.Icon;
            Check(bolt.TranslatePoint(new Point(),w).X>controller.TranslatePoint(new Point(controller.ActualWidth,0),w).X,
                "Bolt clears the gamepad");
            Check(bolt.TranslatePoint(new Point(bolt.ActualWidth,0),w).X<wiredText.X,"Bolt clears the status text");
            if(SystemParameters.ClientAreaAnimation)Check(bolt.HasAnimatedProperties,"Cable pulse");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected,80){VendorXbox=true});
            Check(bolt.Visibility==Visibility.Collapsed&&w.padRow.Status.Text=="已连接","Unplug at same percent");
            w.UpdateLayout();
            Check(padDot.Visibility==Visibility.Visible&&
                (wiredText-padState.TranslatePoint(new Point(),w)).Length<.1,"Restore dot without moving text");
            w.PresentPad(wired);
            Check(bolt.Visibility==Visibility.Visible,"Plug back in");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected,100){VendorXbox=true,ExternalPower=true});
            Check(bolt.Visibility==Visibility.Collapsed&&!bolt.HasAnimatedProperties&&padState.Text=="已充满"&&
                padDot.Visibility==Visibility.Visible,"Full wired pad stops animation and restores dot");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected,100){VendorXbox=true,ExternalPower=true,Charging=true});
            Check(padState.Text=="已充满"&&bolt.Visibility==Visibility.Collapsed,"Full overrides stale charging flag");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected,100){VendorXbox=true});
            Check(padState.Text=="已连接"&&bolt.Visibility==Visibility.Collapsed,"Unplug at full bars");
            w.PresentPad(Gamepad.Sample.FromXbox(100,1,3));
            Check(padState.Text=="已连接","Ignore placeholder 100%");
            w.PresentPad(wired);
            w.PresentPad(Gamepad.Sample.FromHid(91, 4));
            Check(padState.Text=="已连接" && bolt.Visibility==Visibility.Collapsed &&
                padValue.Text=="100","Calibrated blue full reading clears white mode charging");
            w.PresentPad(new Gamepad.Sample(Gamepad.State.Connected, Gamepad.BarPercent(91, 4))
                { VendorXbox=true, ExternalPower=true });
            Check(padState.Text=="已充满" && bolt.Visibility==Visibility.Collapsed &&
                padValue.Text=="100","Calibrated wired full stops the charging pulse");
            w.PresentPad(Gamepad.Sample.FromHid(91, null));
            Check(padState.Text=="已识别" && padValue.Text=="—","No stale HID level");
            w.PresentPad(Gamepad.Sample.FromHid(91, 6));
            Check(padState.Text=="充电中" && padValue.Text=="—","Charging code has no percentage");
            w.PresentPad(wired);
            Check(padState.Text=="充电中"&&bolt.Visibility==Visibility.Visible && padValue.Text=="80",
                "White mode restores percentage and charging");
            if(SystemParameters.ClientAreaAnimation)Check(bolt.HasAnimatedProperties,"Pulse restarts");
            var before=iconImage.Source;
            dummy.Charging=true;dummy.Battery=40;
            w.Present(dummy,null);
            Check(w.audioRow.Dot.Visibility==Visibility.Collapsed,
                "Replace audio dot while charging");
            if(SystemParameters.ClientAreaAnimation){
                Check(w.audioRow.Fill.HasAnimatedProperties,"Battery transition");
                Check(w.audioRow.Bolt.HasAnimatedProperties,"Charging pulse");
                Pump(165);Check(before!=iconImage.Source,"Sky motion");
                w.Present(null,"未连接");Check(w.audioRow.Icon.HasAnimatedProperties,"Connection animation");
            }
            w.SetReadingEnabled(false);
            Check(!Field<DispatcherTimer>(w,"frames").IsEnabled,"No hidden animation");
            var alt=o.Copy();alt.Clock=false;alt.Pad=false;alt.Reverse=true;alt.Motion=false;alt.Scale=115;
            alt.Gap=50;alt.Tone="深色";alt.WeatherMinutes=20;
            Invoke(w,"ApplyPreferences",alt);Pump(100);
            Check(w.padRow.Visibility==Visibility.Collapsed&&w.Width>420,"Layout");
            var window=new Settings(alt.Copy(),v=>{}){Opacity=0,ShowActivated=false,ShowInTaskbar=false};
            window.Show();Pump(60);
            var tabs=Field<TabControl>(window,"tabs");
            for(int i=0;i<tabs.Items.Count;i++){tabs.SelectedIndex=i;Pump(25);}
            Check(tabs.Items.Count==3,"Settings tabs");
            foreach(var edit in Field<System.Collections.Generic.List<Action>>(window,"edits"))edit();
            Field<Preferences>(window,"p").Validate();
            TestSettings(window,tabs);
            window.Close();CheckLivePreview(w);w.Close();
            Console.WriteLine("Motion, charging, layout, settings passed. Animations enabled: "+SystemParameters.ClientAreaAnimation);
            return 0;
        }catch(Exception e){for(;e!=null;e=e.InnerException){Console.WriteLine(e.GetType().Name);Console.WriteLine(e.Message);Console.WriteLine(e.StackTrace);}return 1;}
    }
}
