using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Shell;
using System.Windows.Media;
using System.Threading.Tasks;

internal sealed partial class Settings : Window {
    readonly Preferences p;
    readonly Action<Preferences> apply;
    readonly Action<Preferences> preview;
    readonly System.Windows.Threading.DispatcherTimer pending=new System.Windows.Threading.DispatcherTimer{
        Interval=TimeSpan.FromMilliseconds(85)
    };
    bool collectingPreview,saving,finished;
    void QueuePreview(){
        if(preview==null||!IsLoaded||finished||saving)return;
        pending.Stop();pending.Start();
    }
    void PreviewDraft(){
        pending.Stop();
        if(finished||preview==null||!IsLoaded)return;
        collectingPreview=true;
        try{
            foreach(var edit in edits)edit();
            p.Validate();
        }catch(Exception ex){error.Text=ex.Message;return;}
        finally{collectingPreview=false;}
        error.Text="";
        foreach(var ratio in previewRatios)ratio.Text=p.Scale+"%";
        preview(p.Copy());
    }
    readonly List<Action> edits=new List<Action>();
    readonly TabControl tabs=new TabControl{TabStripPlacement=Dock.Top};
    readonly TextBlock error=Txt("",12,"#B43333");
    StackPanel pane,group;
    const string Primary="#272625",Muted="#706F6B",InkColor="#22211F";
    static Brush Ink(string c){var b=new SolidColorBrush((Color)ColorConverter.ConvertFromString(c));b.Freeze();return b;}
    static TextBlock Txt(string t,double size=13,string color=InkColor,bool bold=false){
        return new TextBlock{Text=t,FontSize=size,FontWeight=bold?FontWeights.SemiBold:FontWeights.Normal,Foreground=Ink(color),
            VerticalAlignment=VerticalAlignment.Center,TextWrapping=TextWrapping.Wrap};
    }
    static Button ButtonFor(string title,bool primary=false){
        var b=new Button{Content=title,MinHeight=32};
        if(primary){b.Background=Ink(Primary);b.BorderBrush=Ink(Primary);b.Foreground=Brushes.White;}
        return b;
    }
    static StackPanel Inline(){return new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};}
    static DockPanel Pair(UIElement left,FrameworkElement right){
        var row=new DockPanel{LastChildFill=true};
        DockPanel.SetDock(right,Dock.Right);row.Children.Add(right);row.Children.Add(left);return row;
    }
    void Page(string name,string glyph){
        var header=Inline();
        header.Children.Add(new TextBlock{Text=glyph,FontFamily=new FontFamily("Segoe MDL2 Assets"),FontSize=14,
            VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,8,0)});
        header.Children.Add(new TextBlock{Text=name,FontSize=14,VerticalAlignment=VerticalAlignment.Center});
        group=null;
        pane=new StackPanel{Margin=new Thickness(24,18,24,18)};
        columns=null;
        if(tabs.Items.Count<2){
            if(widget!=null)pane.Children.Add(DesktopPreview());
            columns=new Grid();
            columns.ColumnDefinitions.Add(new ColumnDefinition());
            columns.ColumnDefinitions.Add(new ColumnDefinition());
            columns.RowDefinitions.Add(new RowDefinition());
            columns.RowDefinitions.Add(new RowDefinition());
            pane.Children.Add(columns);
        }
        var scroll=new ScrollViewer{Content=pane,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled};
        scroll.FontWeight=FontWeights.Normal;
        var item=new TabItem{Header=header,Content=scroll};
        AutomationProperties.SetName(item,name);
        tabs.Items.Add(item);
    }
    static TextBlock Glyph(string glyph,double size,string color){
        var icon=Txt(glyph,size,color);
        icon.FontFamily=new FontFamily("Segoe MDL2 Assets");
        return icon;
    }
    void Section(string name,string glyph){
        group=new StackPanel();
        var heading=Inline();
        heading.HorizontalAlignment=HorizontalAlignment.Left;
        heading.Margin=new Thickness(0,0,0,10);
        var icon=Glyph(glyph,15,"#C95019");
        icon.Margin=new Thickness(0,0,9,0);
        heading.Children.Add(icon);
        heading.Children.Add(Txt(name,15,InkColor,true));
        group.Children.Add(heading);
        var card=new Border{Child=group,CornerRadius=new CornerRadius(15),Background=Brushes.White,
            BorderThickness=new Thickness(1),BorderBrush=Ink("#E9E8E4"),Padding=new Thickness(17,16,17,12)};
        if(columns==null){
            if(pane.Children.Count>1)card.Margin=new Thickness(0,12,0,0);
            pane.Children.Add(card);
        }else{
            var grid=columns;
            int index=grid.Children.Count;
            grid.Children.Add(card);
            grid.SizeChanged+=delegate{
                bool narrow=grid.ActualWidth<694;
                Grid.SetColumn(card,narrow?0:index);
                Grid.SetColumnSpan(card,narrow?2:1);
                Grid.SetRow(card,narrow?index:0);
                card.Margin=new Thickness(!narrow&&index==1?7:0,14,!narrow&&index==0?7:0,0);
            };
        }
    }
    TextBlock Note(string text){
        var t=Txt(text,12,Muted);t.Margin=new Thickness(0,4,0,3);t.LineHeight=17;group.Children.Add(t);return t;
    }
    static StackPanel Caption(string title,string description=null){
        var caption=new StackPanel{VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,10,0)};
        caption.Children.Add(Txt(title));
        if(!String.IsNullOrEmpty(description)){
            var d=Txt(description,12,Muted);d.Margin=new Thickness(0,2,0,0);caption.Children.Add(d);
        }
        return caption;
    }
    FrameworkElement Row(string title,FrameworkElement field,string description=null){
        var grid=Pair(Caption(title,description),field);grid.MinHeight=43;grid.Margin=new Thickness(0,2,0,2);
        AutomationProperties.SetName(field,title);
        group.Children.Add(grid);return grid;
    }
    CheckBox Check(string label,bool current,Action<bool> setter,string description=null){
        var c=new CheckBox{Content=Caption(label,description),IsChecked=current,Margin=new Thickness(0,4,0,4)};
        AutomationProperties.SetName(c,label);
        c.Checked+=delegate{QueuePreview();};c.Unchecked+=delegate{QueuePreview();};
        edits.Add(delegate{setter(c.IsChecked==true);});group.Children.Add(c);return c;
    }
    ComboBox Choice(string label,string value,IEnumerable<string> choices,Action<string> setter){
        var c=new ComboBox{VerticalAlignment=VerticalAlignment.Center,Height=34,ItemsSource=choices.ToArray(),SelectedItem=value,Width=202};
        if(c.SelectedIndex<0)c.SelectedIndex=0;
        c.SelectionChanged+=delegate{QueuePreview();};
        edits.Add(delegate{setter((string)c.SelectedItem);});Row(label,c);return c;
    }
    void Fail(FrameworkElement control,int index,string message){
        if(collectingPreview)throw new ArgumentException(message);
        tabs.SelectedIndex=index;
        Dispatcher.BeginInvoke(new Action(delegate{control.BringIntoView();control.Focus();}));
        throw new ArgumentException(message);
    }
    TextBox Num(string title,int v, Preferences.Limits limits, string unit,Action<int> setter,CheckBox enabledBy=null){
        int lo=limits.Min, hi=limits.Max;
        int index=tabs.Items.Count-1;
        var input=new TextBox{Text=v.ToString(),TextAlignment=TextAlignment.Right,Padding=new Thickness(2,2,2,2),Width=48,MaxLength=4,BorderThickness=new Thickness(0),MinHeight=26};
        AutomationProperties.SetName(input,title+"（"+unit+"）");
        var line=Inline();
        var minus=ButtonFor("−");var plus=ButtonFor("+");
        foreach(var button in new[]{minus,plus}){
            button.Width=30;button.Height=26;button.MinHeight=26;button.Padding=new Thickness(0);button.FontSize=16;
            button.Background=Brushes.Transparent;button.BorderThickness=new Thickness(0);
            AutomationProperties.SetName(button,(button==minus?"减少":"增加")+title);
        }
        Action<int> step=delta=>{
            int value;
            if(!Int32.TryParse(input.Text,out value))value=v;
            input.Text=Math.Max(lo,Math.Min(hi,value+delta)).ToString();
        };
        minus.Click+=delegate{step(-1);};plus.Click+=delegate{step(1);};
        input.PreviewKeyDown+=delegate(object sender,KeyEventArgs e){
            if(e.Key==Key.Up||e.Key==Key.Down){step(e.Key==Key.Up?1:-1);e.Handled=true;}
        };
        var suffix=Txt(unit,12,Muted);suffix.Width=30;suffix.Margin=new Thickness(3,0,2,0);
        line.Children.Add(input);line.Children.Add(suffix);
        line.Children.Add(new Border{Width=1,Height=16,Background=Ink("#E3E2DE")});
        line.Children.Add(minus);line.Children.Add(plus);
        var box=new Border{Child=line,CornerRadius=new CornerRadius(8),BorderBrush=Ink("#E3E2DE"),Background=Brushes.White,
            BorderThickness=new Thickness(1),Height=32,Padding=new Thickness(1,0,1,0),VerticalAlignment=VerticalAlignment.Center};
        input.GotKeyboardFocus+=delegate{box.BorderBrush=Ink(Primary);input.SelectAll();};
        input.LostKeyboardFocus+=delegate{box.BorderBrush=Ink("#E3E2DE");};
        var row=Row(title,box);
        if(enabledBy!=null)Depends(enabledBy,row);
        input.TextChanged+=delegate{QueuePreview();};
        input.ToolTip=lo+" – "+hi+" "+unit;
        edits.Add(delegate{
            int n;
            if(!Int32.TryParse(input.Text,out n)||!limits.Contains(n)){
                if(!row.IsEnabled||collectingPreview)return;
                Fail(input,index,title+"请输入 "+lo+" 到 "+hi+" 之间的整数。");
            }
            setter(n);
        });
        return input;
    }
    static void Depends(CheckBox toggle,FrameworkElement target){
        Action update=delegate{target.IsEnabled=toggle.IsChecked==true;target.Opacity=target.IsEnabled?1:.55;};
        toggle.Checked+=delegate{update();};toggle.Unchecked+=delegate{update();};update();
    }
    void Appearance(){
        Page("外观","\uE790");
        Section("显示","\uE7F4");
        var tones=new System.Windows.Controls.Primitives.UniformGrid{Rows=1};
        foreach(string tone in new[]{"自动","浅色","深色"}){
            var option=new RadioButton{Content=tone,IsChecked=p.Tone==tone};
            option.Checked+=delegate{QueuePreview();};
            tones.Children.Add(option);
        }
        if(!tones.Children.OfType<RadioButton>().Any(t=>t.IsChecked==true))((RadioButton)tones.Children[0]).IsChecked=true;
        edits.Add(delegate{p.Tone=(string)tones.Children.OfType<RadioButton>().First(t=>t.IsChecked==true).Content;});
        Row("文字颜色",new Border{Background=Ink("#F2F1EE"),CornerRadius=new CornerRadius(9),
            Width=202,Height=34,Padding=new Thickness(3),Child=tones,VerticalAlignment=VerticalAlignment.Center});
        Choice("字体",p.Font,Fonts.SystemFontFamilies.Select(f=>f.Source).Where(Preferences.ValidFont).Distinct().OrderBy(f=>f),v=>p.Font=v);
        Num("整体缩放",p.Scale,Preferences.ScaleRange,"%",v=>p.Scale=v);
        Check("启用动画",p.Motion,v=>p.Motion=v);
        Section("布局","\uE8A9");
        Check("设备放在左侧",p.Reverse,v=>p.Reverse=v);
        Check("手柄显示在耳机上方",p.SwapDevices,v=>p.SwapDevices=v);
        Num("左右间距",p.Gap,Preferences.GapRange,"px",v=>p.Gap=v);
        Num("上下间距",p.RowGap,Preferences.RowGapRange,"px",v=>p.RowGap=v);
    }
    CheckBox weatherSwitch;
    void Modules(){
        Page("模块","\uECA5");
        Section("桌面内容","\uE80A");
        var clock=Check("时间与日期",p.Clock,v=>p.Clock=v);
        weatherSwitch=Check("天气与气温",p.Weather,v=>p.Weather=v);
        var audio=Check("蓝牙耳机",p.Audio,v=>p.Audio=v);
        var pad=Check("飞智黑武士 4",p.Pad,v=>p.Pad=v);

        edits.Add(delegate{if(!p.Clock&&!p.Weather&&!p.Audio&&!p.Pad)Fail(clock,1,"请至少保留一个桌面模块。");});
        Section("设备刷新间隔","\uE72C");
        Num("蓝牙耳机",p.HeadSeconds,Preferences.HeadSecondsRange,"秒",v=>p.HeadSeconds=v,audio);
        Num("手柄",p.PadSeconds,Preferences.PadSecondsRange,"秒",v=>p.PadSeconds=v,pad);
    }
    void WeatherPage(){
        Page("天气","\uE753");
        var off=Txt("天气模块已关闭。可在「模块」中开启。",12,Muted);
        off.Margin=new Thickness(0,12,0,0);pane.Children.Add(off);
        Action showOff=delegate{off.Visibility=weatherSwitch.IsChecked==true?Visibility.Collapsed:Visibility.Visible;};
        weatherSwitch.Checked+=delegate{showOff();};weatherSwitch.Unchecked+=delegate{showOff();};showOff();
        Credentials();
        Section("预报地点","\uE707");
        var input=new TextBox{Text=p.City,MaxLength=72,Margin=new Thickness(0,0,8,0)};
        AutomationProperties.SetName(input,"城市名或坐标");
        var search=ButtonFor("搜索");search.Width=78;
        group.Children.Add(Pair(input,search));
        var results=new ComboBox{Visibility=Visibility.Collapsed,Margin=new Thickness(0,8,0,0)};
        AutomationProperties.SetName(results,"选择匹配的城市");group.Children.Add(results);
        var current=Note("");
        var original=new Place{Name=p.City,Lat=p.Lat,Lon=p.Lon};
        Place selected=original;
        Action showPlace=delegate{current.Text=selected.Name+"    "+selected.Lat.ToString("F4")+", "+selected.Lon.ToString("F4");};
        showPlace();
        string searched=p.City;
        input.TextChanged+=delegate{
            results.Visibility=Visibility.Collapsed;selected=original;searched=original.Name;showPlace();QueuePreview();
        };
        results.SelectionChanged+=delegate{
            var place=results.SelectedItem as Place;
            if(place!=null){selected=place;showPlace();QueuePreview();}
        };
        Func<Task> lookup=async delegate{
            if(!search.IsEnabled)return;
            var q=input.Text.Trim();
            search.IsEnabled=false;error.Text="";search.Content="查询中";
            try{
                var draft=p.Copy();
                if(!q.Contains(",")&&!q.Contains("，"))Configure(draft);
                var matches=await Task.Run(()=>Place.Search(q,draft));
                if(!IsLoaded||q!=input.Text.Trim())return;
                if(matches.Length==0){error.Text="未找到城市，请尝试地级市名或拼音。";return;}
                searched=q;results.ItemsSource=matches;results.SelectedIndex=0;results.Visibility=Visibility.Visible;
            }catch(ArgumentException ex){error.Text=ex.Message;}
            catch(WeatherError ex){error.Text=ex.Message;}
            catch(Exception){error.Text="查询失败，请检查网络或改用坐标。";}
            finally{search.Content="搜索";search.IsEnabled=true;}
        };
        search.Click+=async delegate{await lookup();};
        input.KeyDown+=async delegate(object sender,KeyEventArgs e){if(e.Key==Key.Enter){e.Handled=true;await lookup();}};
        edits.Add(delegate{
            if(!collectingPreview&&(input.Text.Trim()!=searched||!search.IsEnabled))Fail(input,2,"请先搜索并选择预报地点，再保存。");
            p.City=selected.Name;p.Lat=selected.Lat;p.Lon=selected.Lon;
        });
        Note("可输入城市名、拼音或“名称,纬度,经度”。");
        Section("天气显示","\uE753");
        Depends(weatherSwitch,group);
        Check("显示今日高低温",p.Daily,v=>p.Daily=v);
        Num("实况刷新间隔",p.WeatherMinutes,Preferences.WeatherMinutesRange,"分钟",v=>p.WeatherMinutes=v);
        Check("未来两小时雨强",p.RainChart,v=>p.RainChart=v,"每根柱子代表 5 分钟，无雨时自动隐藏。");
        Section("气象预警与降温","\uE7BA");
        Depends(weatherSwitch,group);
        var warnings=Check("显示气象预警",p.Warnings,v=>p.Warnings=v,"在组件下方按级别列出，点击查看预警原文。");
        var pulse=Check("橙色、红色预警图标呼吸闪烁",p.PriorityPulse,v=>p.PriorityPulse=v,"开启外观动画后生效。");
        Depends(warnings,pulse);
        var cooling=Check("明日降温提醒",p.Cooling,v=>p.Cooling=v,"比较今明两天的最高温，点击提醒可关闭。");
        Num("降温达到",p.CoolingDegrees,Preferences.DropRange,"°C",v=>p.CoolingDegrees=v,cooling);
        Section("降雨提醒","\uE7ED");
        Depends(weatherSwitch,group);
        var alerts=Check("未来 3 小时有雨时提醒",p.Alerts,v=>p.Alerts=v);
        Num("降雨概率阈值",p.Threshold,Preferences.ThresholdRange,"%",v=>p.Threshold=v,alerts);
        Note("达到阈值后，优先显示分钟预报时段。点击提醒可关闭。");
        var hint=Txt("北京时间     和风天气 · 每 5 分钟检查降雨，每两小时最多提醒一次。",12,Muted);
        hint.Margin=new Thickness(0,4,0,0);pane.Children.Add(hint);
    }
    void Save(){
        pending.Stop();saving=true;
        try{
            foreach(var edit in edits)edit();
            p.Save();apply(p.Copy());finished=true;Close();
        }catch(Exception e){error.Text=e.Message;}
        finally{saving=false;}
    }
    Button WindowButton(string glyph,string label,Action click){
        var button=ButtonFor("");
        button.Content=Glyph(glyph,11,Muted);
        button.Width=38;
        button.Padding=new Thickness(0);
        button.BorderThickness=new Thickness(0);
        button.Background=Brushes.Transparent;
        button.ToolTip=label;
        AutomationProperties.SetName(button,label);
        button.Click+=delegate{click();};
        return button;
    }
    readonly FrameworkElement widget;
    Grid columns;
    readonly List<Border> previews=new List<Border>();
    readonly List<TextBlock> previewRatios=new List<TextBlock>();
    bool? previewDark;
    static Brush PreviewBackground(bool light){
        var brush=new LinearGradientBrush{StartPoint=new Point(0,0),EndPoint=new Point(1,.45)};
        var colors=light?new[]{"#FFAC79","#FFDFC5","#FBF1E7","#E6E2DD","#FFCE9C"}:
            new[]{"#A44423","#502727","#222023","#282527","#874225"};
        double[] stops={0,.21,.46,.8,1};
        for(int i=0;i<colors.Length;i++)brush.GradientStops.Add(new GradientStop(((SolidColorBrush)Ink(colors[i])).Color,stops[i]));
        brush.Freeze();
        return brush;
    }
    internal void SetPreviewTone(bool darkInk){
        if(previewDark==darkInk)return;
        previewDark=darkInk;
        var background=PreviewBackground(darkInk);
        foreach(var card in previews)card.Background=background;
    }
    Border DesktopPreview(){
        var surface=new Grid();
        var art=new Canvas{Width=740,Height=178};
        for(int i=0;i<28;i++){
            var curve=new PathGeometry();
            var line=new PathFigure{StartPoint=new Point(-10,30+i*5)};
            line.Segments.Add(new BezierSegment(new Point(145,38+i*6),new Point(45+i*6,150),new Point(300,206+i*4),true));
            curve.Figures.Add(line);
            art.Children.Add(new System.Windows.Shapes.Path{Data=curve,Stroke=Ink("#45FFA76F"),StrokeThickness=.85});
        }
        surface.Children.Add(new Viewbox{Child=art,Stretch=Stretch.Fill});
        var mirror=new System.Windows.Shapes.Rectangle{Fill=new VisualBrush(widget){AutoLayoutContent=false,Stretch=Stretch.Uniform}};
        mirror.SetBinding(WidthProperty,new System.Windows.Data.Binding("ActualWidth"){Source=widget});
        mirror.SetBinding(HeightProperty,new System.Windows.Data.Binding("ActualHeight"){Source=widget});
        surface.Children.Add(new Viewbox{Child=mirror,StretchDirection=System.Windows.Controls.StretchDirection.DownOnly,Margin=new Thickness(18,12,18,12)});
        var ratio=Txt(p.Scale+"%",11,"#FFFFFF",true);
        var badge=new Border{Child=ratio,CornerRadius=new CornerRadius(6),Background=Ink("#90000000"),
            HorizontalAlignment=HorizontalAlignment.Right,VerticalAlignment=VerticalAlignment.Top,
            Padding=new Thickness(7,3,7,3),Margin=new Thickness(11)};
        surface.Children.Add(badge);
        previewRatios.Add(ratio);
        surface.SizeChanged+=delegate{
            badge.Visibility=surface.ActualWidth>620?Visibility.Visible:Visibility.Collapsed;
            surface.Clip=new RectangleGeometry(new Rect(surface.RenderSize),15,15);};
        var card=new Border{Height=178,Child=surface,CornerRadius=new CornerRadius(15),IsHitTestVisible=false};
        previews.Add(card);
        return card;
    }
    FrameworkElement TitleBar(){
        WindowChrome.SetWindowChrome(this,new WindowChrome{CaptionHeight=48,ResizeBorderThickness=new Thickness(5),
            GlassFrameThickness=new Thickness(0),CornerRadius=new CornerRadius(0),UseAeroCaptionButtons=false});
        var controls=Inline();
        WindowChrome.SetIsHitTestVisibleInChrome(controls,true);
        controls.Children.Add(WindowButton("\uE921","最小化",()=>SystemCommands.MinimizeWindow(this)));
        var zoom=WindowButton("\uE922","最大化",delegate{
            if(WindowState==WindowState.Maximized)SystemCommands.RestoreWindow(this);
            else SystemCommands.MaximizeWindow(this);
        });
        controls.Children.Add(zoom);
        controls.Children.Add(WindowButton("\uE8BB","关闭",Close));
        var brand=Inline();
        var mark=new Grid{Width=28,Height=28,Margin=new Thickness(0,0,9,0)};
        mark.Children.Add(new Border{CornerRadius=new CornerRadius(8),Background=Ink(InkColor)});
        mark.Children.Add(new System.Windows.Shapes.Path{Data=Geometry.Parse("M6,7 H12 V21 H6 Z M15,15 H22 V21 H15 Z"),Fill=Brushes.White});
        mark.Children.Add(new System.Windows.Shapes.Ellipse{Width=7,Height=7,Margin=new Thickness(15,6,6,15),Fill=Ink("#FF7736")});
        brand.Children.Add(mark);
        brand.Children.Add(Txt("DeskGlimpse",17,InkColor,true));
        brand.Children.Add(Txt("   /   设置",13,Muted));
        var bar=Pair(brand,controls);
        bar.Height=54;
        bar.Margin=new Thickness(21,0,10,0);
        StateChanged+=delegate{
            bool max=WindowState==WindowState.Maximized;
            ((TextBlock)zoom.Content).Text=max?"\uE923":"\uE922";
            zoom.ToolTip=max?"还原":"最大化";
            AutomationProperties.SetName(zoom,(string)zoom.ToolTip);
            ((Grid)Content).Margin=max?SystemParameters.WindowResizeBorderThickness:new Thickness(0);
        };
        return bar;
    }
    internal Settings(Preferences draft,Action<Preferences> save,Action<Preferences> showPreview=null,FrameworkElement liveWidget=null) {
        widget=liveWidget;
        p=draft;apply=save;preview=showPreview;
        pending.Tick+=delegate{PreviewDraft();};
        Closed+=delegate{finished=true;pending.Stop();};
        Title="DeskGlimpse 设置";Width=Math.Min(792,SystemParameters.WorkArea.Width-28);Height=Math.Min(646,SystemParameters.WorkArea.Height-32);
        MinWidth=Math.Min(440,Width);MinHeight=Math.Min(348,Height);WindowStartupLocation=WindowStartupLocation.CenterScreen;
        FontFamily=new FontFamily("Segoe UI, Microsoft YaHei UI");FontSize=13;Foreground=Ink(InkColor);Background=Brushes.White;
        UseLayoutRounding=true;TextOptions.SetTextFormattingMode(this,TextFormattingMode.Display);
        Resources=(ResourceDictionary)System.Windows.Markup.XamlReader.Parse(Theme);
        var frame=new Grid{Background=Background};
        var root=new DockPanel{Background=Ink("#F7F6F3")};
        frame.Children.Add(root);
        var bar=new Border{Child=TitleBar(),Background=Brushes.White};
        DockPanel.SetDock(bar,Dock.Top);
        root.Children.Add(bar);
        var ok=ButtonFor("保存",true);var cancel=ButtonFor("取消");ok.Margin=new Thickness(8,0,0,0);
        ok.Width=cancel.Width=88;ok.Height=cancel.Height=34;
        ok.Click+=delegate {Save();};cancel.Click+=delegate {Close();};
        var buttons=Inline();buttons.Children.Add(cancel);buttons.Children.Add(ok);
        error.Margin=new Thickness(0,0,12,0);
        var hint=Inline();
        hint.Children.Add(Glyph("\uE7B3",14,Primary));
        hint.Children.Add(Txt("  实时预览已开启",12,Muted));
        var status=new Grid();
        status.Children.Add(hint);
        status.Children.Add(error);
        Action showHint=delegate{
            hint.Visibility=preview!=null&&tabs.SelectedIndex!=2&&error.Text.Length==0?Visibility.Visible:Visibility.Collapsed;
        };
        tabs.SelectionChanged+=delegate{showHint();};
        var descriptor=System.ComponentModel.DependencyPropertyDescriptor.FromProperty(TextBlock.TextProperty,typeof(TextBlock));
        EventHandler updateHint=delegate{showHint();};
        descriptor.AddValueChanged(error,updateHint);
        Closed+=delegate{descriptor.RemoveValueChanged(error,updateHint);};
        var footer=new Border{Child=Pair(status,buttons),MinHeight=64,Padding=new Thickness(24,8,24,8),
            Background=Brushes.White,BorderBrush=Ink("#E9E8E4"),BorderThickness=new Thickness(0,1,0,0)};
        DockPanel.SetDock(footer,Dock.Bottom);
        root.Children.Add(footer);
        root.Children.Add(tabs);
        Content=frame;
        Appearance();Modules();WeatherPage();
        SetPreviewTone(p.Tone=="深色");
        KeyDown+=delegate(object sender,KeyEventArgs e){
            if(e.Key==Key.S&&Keyboard.Modifiers==ModifierKeys.Control){e.Handled=true;Save();}
            else if(e.Key==Key.Escape){e.Handled=true;Close();}
        };
    }
}
