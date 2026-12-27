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

[assembly: AssemblyTitle("耳机电量")]
[assembly: AssemblyDescription("蓝牙耳机与飞智手柄电量")]
[assembly: AssemblyVersion("2.7.2.0")]

internal class Widget : Window {
    static SolidColorBrush Ink(string hex) {
        var b=(SolidColorBrush)new BrushConverter().ConvertFromString(hex);
        b.Freeze(); return b;
    }
    static LinearGradientBrush Gradient(string a,string b,double angle) {
        return new LinearGradientBrush(Ink(a).Color,Ink(b).Color,angle);
    }
    static TextBlock Label(double size,string color,FontWeight weight) {
        return new TextBlock {FontSize=size,Foreground=Ink(color),FontWeight=weight,
            VerticalAlignment=VerticalAlignment.Center,TextTrimming=TextTrimming.CharacterEllipsis};
    }
    readonly TextBlock name=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly TextBlock status=Label(12,"#FFFFFF",FontWeights.SemiBold);
    readonly TextBlock number=Label(28,"#FFFFFF",FontWeights.SemiBold);
    readonly TextBlock unit=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly Ellipse dot=new Ellipse {Width=6,Height=6,Margin=new Thickness(0,1,6,0)};
    readonly Border fill=new Border {CornerRadius=new CornerRadius(3),HorizontalAlignment=HorizontalAlignment.Left};
    readonly Image buds=new Image();
    readonly DispatcherTimer timer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(15)};
    bool busy,closing;

    readonly DispatcherTimer padTimer=new DispatcherTimer {Interval=TimeSpan.FromSeconds(5)};
    readonly Image padIcon=new Image();
    readonly StackPanel padSub=new StackPanel {Orientation=Orientation.Horizontal,Margin=new Thickness(1,2,0,0)};
    readonly TextBlock padState=Label(12,"#FFFFFF",FontWeights.SemiBold);
    readonly TextBlock padNumber=Label(28,"#FFFFFF",FontWeights.SemiBold);
    readonly TextBlock padUnit=Label(15,"#FFFFFF",FontWeights.Bold);
    readonly Border padFill=new Border {CornerRadius=new CornerRadius(3),HorizontalAlignment=HorizontalAlignment.Left};
    int? firstPercent,minimumPercent;
    bool wasDirect,wasVendor;
    readonly Ellipse padDot=new Ellipse {Width=6,Height=6,Margin=new Thickness(0,1,6,0)};
    readonly Grid padRow=new Grid {Height=60,Width=216,Margin=new Thickness(0,16,0,0)};
    bool pollingPad;
    string headphoneTitle="耳机电量";

    void CreatePadRow() {
        padIcon.Width=50;
        padIcon.Height=35;
        padIcon.HorizontalAlignment=HorizontalAlignment.Left;
        padIcon.VerticalAlignment=VerticalAlignment.Center;
        padIcon.Margin=new Thickness(-5,0,0,0);
        padIcon.Source=VaderArt.Render(400,true);
        RenderOptions.SetBitmapScalingMode(padIcon,BitmapScalingMode.HighQuality);
        var detail=new Image {Width=220,Height=154,Source=VaderArt.Render(880,false)};
        RenderOptions.SetBitmapScalingMode(detail,BitmapScalingMode.HighQuality);
        var enlarged=new StackPanel();
        enlarged.Children.Add(detail);
        var caption=Label(11.5,"#E7EDF4",FontWeights.Medium);
        caption.Margin=new Thickness(1,10,1,0);
        caption.TextAlignment=TextAlignment.Center;
        caption.SetBinding(TextBlock.TextProperty,new System.Windows.Data.Binding("ToolTip"){Source=padRow});
        enlarged.Children.Add(caption);
        padIcon.ToolTip=new ToolTip {
            Background=Ink("#FC1A2431"),BorderThickness=new Thickness(0),Padding=new Thickness(12),
            Content=enlarged,HasDropShadow=true
        };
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
        if(!online || wasDirect!=sample.Direct || wasVendor!=sample.VendorXbox) {firstPercent=null; minimumPercent=null;}
        wasDirect=sample.Direct;
        wasVendor=sample.VendorXbox;
        if(p.HasValue) {
            firstPercent=firstPercent ?? p;
            minimumPercent=Math.Min(p.Value,minimumPercent ?? p.Value);
        }
        padState.Text=sample.Charging ? "充电中" : online ? "已连接" :
            state==Gamepad.State.Detected ? "已识别" : state==Gamepad.State.Offline ? "未连接" :
            state==Gamepad.State.Checking ? "检测中" : "状态未知";
        string accent=!online ? (state==Gamepad.State.Detected ? "#FFD181" : "#DCE6EF") :
            p<=10 ? "#FF817D" : p<=20 ? "#FFCB70" : "#75FFD6";
        padIcon.Opacity=online ? 1.0 : .66;
        padDot.Fill=online ? Ink("#75FFD6") : Ink(accent);
        padNumber.Text=p.HasValue ? p.Value.ToString() : (band ?? "—");
        padNumber.Foreground=Ink(band=="空" ? "#FF817D" : band=="低" ? "#FFCB70" : "#FAFCFF");
        padUnit.Visibility=p.HasValue ? Visibility.Visible : Visibility.Collapsed;
        padFill.Background=Gradient(p<=10 ? "#FF606C" : p<=20 ? "#FF9857" : "#38CDBA",accent,0);
        padFill.Width=band==null ? p.GetValueOrDefault()*2.16 : sample.Level.Value*72;
        string info;
        if(sample.VendorXbox) {
            info="XInput · 飞智设备信息直读（估算值）";
        } else if(sample.Direct) {
            info=sample.Charging ? "手柄正在充电，当前未上报电量档位。" :
                 !p.HasValue ? "DInput · 等待手柄回复" :
                 "DInput · 手柄上报 "+sample.Level+"/5 格，约 "+p+"%\n每格对应约 20% 电量";
            if(sample.Cached)info+="\n本次未收到回复，保留上次读数。";
        } else {
            info=band!=null ? "XInput · 系统电量档位："+band+"（空、低、中、满）" :
                 p.HasValue ? "XInput · Windows 电量报告" :
                 online ? "XInput · 系统无可信读数。" :
                 state==Gamepad.State.Detected ? "已识别 USB 设备，无法确认唯一在线手柄。" :
                 "请检查手柄和接收器的连接。";
        }
        if(sample.FilterStatus!=null)info+="\n"+sample.FilterStatus;
        if(p.HasValue)info+="\n本次初始读数 "+firstPercent+"%    最低 "+minimumPercent+"%";
        padRow.ToolTip="黑武士4  ·  "+(p.HasValue ? p.Value+"%" : padState.Text)+"\n"+info+
            (online ? "\n上次读取 " : "\n上次检查 ")+sample.When.ToLocalTime().ToString("HH:mm:ss");
        UpdateTitle();
    }
    void UpdateTitle() {
        Title=headphoneTitle+"  ·  黑武士4 "+padState.Text+
            (padUnit.Visibility==Visibility.Visible ? " "+padNumber.Text+"%" : padNumber.Text=="—" ? "" : " 电量"+padNumber.Text);
    }

    async void RefreshPad(bool refresh=false) {
        if(pollingPad || closing) return;
        pollingPad=true;
        try {
            var result=await Task.Run(()=>Gamepad.Measure(refresh));
            if(!closing) PresentPad(result);
        } finally {pollingPad=false;}
    }
    void RefreshAll() { RefreshPad(true); RefreshData(); }

    internal Widget() {
        Title="耳机电量";
        WindowStyle=WindowStyle.None;
        ResizeMode=ResizeMode.NoResize;
        AllowsTransparency=true;
        Background=Brushes.Transparent;
        ShowInTaskbar=false;
        ShowActivated=false;
        Width=234; Height=154;
        UseLayoutRounding=true;
        SnapsToDevicePixels=true;
        TextOptions.SetTextFormattingMode(this,TextFormattingMode.Ideal);
        TextOptions.SetTextRenderingMode(this,TextRenderingMode.Grayscale);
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
        var detail=new Image {Width=220,Height=145,Source=EarbudArt.Render(880,false)};
        RenderOptions.SetBitmapScalingMode(detail,BitmapScalingMode.HighQuality);
        var enlarged=new StackPanel();
        enlarged.Children.Add(detail);
        var caption=Label(12,"#F1F6FB",FontWeights.Medium);
        caption.Margin=new Thickness(1,10,1,0);
        caption.TextAlignment=TextAlignment.Center;
        caption.SetBinding(TextBlock.TextProperty,new System.Windows.Data.Binding("ToolTip"){Source=this});
        enlarged.Children.Add(caption);
        buds.ToolTip=new ToolTip {Background=Ink("#FC1A2431"),BorderThickness=new Thickness(0),
            Padding=new Thickness(12),Content=enlarged,HasDropShadow=true};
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
        var rows=new StackPanel {Width=216};
        rows.Children.Add(layout);
        rows.Children.Add(padRow);
        // Shadow only the backing copy. Keep foreground text, art and bars
        // outside all effect surfaces, snapped to the physical pixel grid.
        var layers=new Grid {Width=216,Height=136,Margin=new Thickness(9),SnapsToDevicePixels=true};
        var shadow=new Rectangle {
            IsHitTestVisible=false,Margin=new Thickness(-6,0,0,0),
            Fill=Ink("#F307101C"),OpacityMask=new VisualBrush(rows) {AutoLayoutContent=false,Stretch=Stretch.Fill,
                ViewboxUnits=BrushMappingMode.Absolute,Viewbox=new Rect(-6,0,222,136)},
            Effect=new DropShadowEffect {Color=Color.FromRgb(5,12,21),Opacity=1,ShadowDepth=.9,BlurRadius=3.25,Direction=270}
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
        Closing+=delegate {closing=true;};
        Closed+=delegate {timer.Stop();padTimer.Stop();SystemParameters.StaticPropertyChanged-=SettingsChanged;};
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
        name.Text=item==null ? "蓝牙耳机" : item.Name;
        name.MaxWidth=p==100 ? 88 : (p.HasValue ? 102 : 116);
        status.Text=item==null ? message : !p.HasValue ? "未上报电量" : p<=20 ? "电量低" : "已连接";
        number.Text=p.HasValue ? p.Value.ToString() : "—";
        unit.Visibility=p.HasValue ? Visibility.Visible : Visibility.Collapsed;
        string accent=!p.HasValue ? "#E4EBF3" : p<=10 ? "#FF817D" : p<=20 ? "#FFCB70" : "#75FFD6";
        var tone=Ink(accent);
        dot.Fill=tone; buds.Opacity=item==null ? .7 : 1;
        status.Foreground=p<=20 ? tone : Ink("#FAFCFF");
        number.Foreground=p.HasValue ? Ink("#FAFCFF") : Ink("#E4EBF3");
        fill.Background=Gradient(p<=10 ? "#FF606C" : p<=20 ? "#FF9857" : "#38CDBA",accent,0);
        fill.Width=p.GetValueOrDefault()*2.16;
        string info=item==null ? message : item.Name+"  "+(p.HasValue ? number.Text+"%" : "未上报电量");
        headphoneTitle="耳机电量 · "+info; UpdateTitle();
        ToolTip=info+"\n上次检查 "+DateTime.Now.ToString("HH:mm:ss")+"  ·  右键打开菜单";
    }

    internal void SetReadingEnabled(bool enabled) {
        if(closing || timer.IsEnabled==enabled) return;
        if(enabled) { timer.Start(); padTimer.Start(); RefreshPad(); RefreshData(); }
        else { timer.Stop(); padTimer.Stop(); }
    }

    async void RefreshData() {
        if(busy || closing) return;
        busy=true;
        try {
            var device=await Task.Run(()=>AudioDevices.Connected().FirstOrDefault());
            if(!closing) Present(device,"未连接");
        } catch(Exception ex) {
            if(closing) return;
            Present(null,"读取失败");
            ToolTip=ex.Message+"\n双击重试";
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
