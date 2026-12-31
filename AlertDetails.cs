using System;
using System.Linq;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;

internal sealed class AlertDetails : Window {
    readonly StackPanel panel=new StackPanel{Margin=new Thickness(18,0,18,3)};
    readonly ScrollViewer scroll=new ScrollViewer{VerticalScrollBarVisibility=ScrollBarVisibility.Auto,Margin=new Thickness(0,0,0,13)};
    readonly DockPanel header=new DockPanel{Margin=new Thickness(18,15,12,13)};
    string selected,rendered;
    internal string SelectedId {get{return selected;}}
    static SolidColorBrush BrushOf(string hex){
        return (SolidColorBrush)new BrushConverter().ConvertFromString(hex);
    }
    bool darkInk;
    Brush Ink,Muted,Rule;
    readonly Path closeIcon=new Path{Data=Geometry.Parse("M0,0 L10,10 M10,0 L0,10"),StrokeThickness=1.6};
    void Palette(bool dark){
        darkInk=dark;
        Ink=BrushOf(dark?"#122537":"#FAFCFF");
        Muted=BrushOf(dark?"#324552":"#E4EBF3");
        Rule=BrushOf(dark?"#65122537":"#65FFFFFF");
        closeIcon.Stroke=Muted;
        ((Border)Content).Effect=new System.Windows.Media.Effects.DropShadowEffect{
            Color=dark?Colors.White:Colors.Black,Opacity=.95,BlurRadius=4,ShadowDepth=1,Direction=270};
    }
    SolidColorBrush Accent(WeatherAlert a){
        if(darkInk)return BrushOf(a.Rank==4?"#AD172C":a.Rank==3?"#9C4100":a.Rank==2?"#805400":"#005683");
        return BrushOf(a.Rank==4?"#FF928E":a.Rank==3?"#FFB455":a.Rank==2?"#FFE583":"#90DDFF");
    }
    internal void SelectAlert(string id){
        selected=id;
        scroll.ScrollToHome();
    }
    internal AlertDetails(){
        Width=Math.Min(396,SystemParameters.WorkArea.Width-16);
        MaxHeight=Math.Min(560,SystemParameters.WorkArea.Height-16);
        SizeToContent=SizeToContent.Height;
        WindowStartupLocation=WindowStartupLocation.Manual;
        WindowStyle=WindowStyle.None;
        ResizeMode=ResizeMode.NoResize;
        AllowsTransparency=true;
        ShowInTaskbar=false;
        FontFamily=new FontFamily("Segoe UI, Microsoft YaHei UI");
        Background=Brushes.Transparent;
        var layout=new DockPanel();
        DockPanel.SetDock(header,Dock.Top);
        layout.Children.Add(header);
        layout.Children.Add(scroll);
        scroll.Content=panel;
        scroll.Resources.Add(typeof(System.Windows.Controls.Primitives.ScrollBar),
            System.Windows.Markup.XamlReader.Parse(@"
            <Style xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' TargetType='ScrollBar'>
              <Setter Property='Width' Value='10'/>
              <Setter Property='Template'>
                <Setter.Value>
                  <ControlTemplate TargetType='ScrollBar'>
                    <Track Name='PART_Track' IsDirectionReversed='True' Orientation='Vertical'>
                      <Track.DecreaseRepeatButton><RepeatButton Opacity='0' Command='ScrollBar.PageUpCommand'/></Track.DecreaseRepeatButton>
                      <Track.Thumb>
                        <Thumb>
                          <Thumb.Template>
                            <ControlTemplate TargetType='Thumb'>
                              <Border Background='Transparent'>
                                <Border Margin='2,0,4,0' CornerRadius='2' Background='#70C5D5E1'/>
                              </Border>
                            </ControlTemplate>
                          </Thumb.Template>
                        </Thumb>
                      </Track.Thumb>
                      <Track.IncreaseRepeatButton><RepeatButton Opacity='0' Command='ScrollBar.PageDownCommand'/></Track.IncreaseRepeatButton>
                    </Track>
                  </ControlTemplate>
                </Setter.Value>
              </Setter>
            </Style>"));
        // A single alpha step keeps the gaps between lines responsive to the mouse wheel.
        Content=new Border{Background=BrushOf("#01000000"),Child=layout};
        Palette(false);
        var close=new Button{Width=30,Height=30,VerticalAlignment=VerticalAlignment.Top,
            Background=Brushes.Transparent,BorderThickness=new Thickness(0),ToolTip="关闭 (Esc)",
            Content=closeIcon};
        System.Windows.Automation.AutomationProperties.SetName(close,"关闭");
        close.Click+=delegate{Close();};
        DockPanel.SetDock(close,Dock.Right);
        header.Children.Add(close);
        header.MouseLeftButtonDown+=delegate{DragMove();};
        PreviewKeyDown+=delegate(object sender,KeyEventArgs e){if(e.Key==Key.Escape)Close();};
    }
    internal void PlaceBelow(Window widget){
        var area=SystemParameters.WorkArea;
        Left=Math.Max(area.Left+8,Math.Min(widget.Left+widget.Width-8,area.Right-8)-Width);
        double top=widget.Top+widget.Height+6;
        MaxHeight=Math.Min(560,Math.Max(Math.Min(240,area.Height-16),area.Bottom-top-8));
        Top=Math.Max(area.Top+8,Math.Min(top,area.Bottom-MaxHeight-8));
    }
    static TextBlock Text(string text,double size,Brush color){
        return new TextBlock{Text=text,Foreground=color,FontSize=size,TextWrapping=TextWrapping.Wrap,
            LineHeight=Math.Ceiling(size*1.6),LineStackingStrategy=LineStackingStrategy.BlockLineHeight};
    }
    DockPanel Heading(string city,WeatherAlert alert){
        var accent=Accent(alert);
        var row=new DockPanel();
        row.Children.Add(new Border{Width=40,Height=40,CornerRadius=new CornerRadius(12),
            Margin=new Thickness(0,3,12,0),VerticalAlignment=VerticalAlignment.Top,
            Child=new Path{Stroke=accent,StrokeThickness=1.8,
                StrokeLineJoin=PenLineJoin.Round,StrokeStartLineCap=PenLineCap.Round,StrokeEndLineCap=PenLineCap.Round,
                HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Center,
                Data=Geometry.Parse("M10,2 Q12,-1 14,2 L23,18 Q24,21 21,21 H3 Q0,21 1,18 Z M12,8 V13 M12,16.5 V17")}});
        var labels=new StackPanel();
        var title=Text(alert.headline??alert.Title,16,accent);
        title.FontWeight=FontWeights.SemiBold;
        labels.Children.Add(title);
        labels.Children.Add(Text(String.Join(" · ",new[]{city,alert.Byline}.Where(s=>!String.IsNullOrWhiteSpace(s))),12,Muted));
        row.Children.Add(labels);
        return row;
    }
    void Divider(){
        panel.Children.Add(new Border{Height=1,Background=Rule,Margin=new Thickness(0,0,0,11)});
    }
    void Line(string s,double size,Brush brush){
        if(!String.IsNullOrWhiteSpace(s))panel.Children.Add(Text(s,size,brush));
    }
    internal void Update(string city,WeatherAlert[] alerts,SignalReport report,bool stale,bool dark=false){
        if(dark!=darkInk)Palette(dark);
        string key=String.Join("|",city,dark,stale,report.ReadAt.Ticks,selected,String.Join(",",alerts.Select(a=>a.id)));
        if(key==rendered)return;
        rendered=key;
        Title=city+" · 气象预警";
        panel.Children.Clear();
        if(header.Children.Count>1)header.Children.RemoveAt(1);
        if(alerts.Length>1){
            var summary=Text(Title+"（"+alerts.Length+"）",16,Ink);
            summary.FontWeight=FontWeights.SemiBold;
            header.Children.Add(summary);
            Divider();
        }
        if(stale){
            var notice=Text("预警更新失败，请以当地气象台最新发布为准。",13,BrushOf(dark?"#AD172C":"#FFAD99"));
            notice.Margin=new Thickness(0,0,0,10);
            panel.Children.Add(notice);
        }
        foreach(var a in alerts.OrderByDescending(a=>a.id==selected)){
            var heading=Heading(city,a);
            if(alerts.Length==1)header.Children.Add(heading);
            else {
                heading.Margin=new Thickness(0,panel.Children.Count==1?0:15,0,12);
                panel.Children.Add(heading);
            }
            if(String.IsNullOrWhiteSpace(a.description)&&String.IsNullOrWhiteSpace(a.instruction))continue;
            Divider();
            Line(a.description,13.5,Ink);
            if(!String.IsNullOrWhiteSpace(a.instruction)){
                var label=Text("防御指南",13,Accent(a));
                label.Margin=new Thickness(0,10,0,4);
                label.FontWeight=FontWeights.SemiBold;
                panel.Children.Add(label);
                Line(Regex.Replace(a.instruction,@"(?<=[。；])[^\S\r\n]*(?=\d+[.、．])","\n"),13.5,Ink);
            }
        }
        if(!String.IsNullOrWhiteSpace(report.Source)){
            var source=Text(report.Source,11.5,Muted);
            panel.Children.Add(new Border{BorderBrush=Rule,BorderThickness=new Thickness(0,1,0,0),
                Margin=new Thickness(0,13,0,0),Padding=new Thickness(0,9,0,0),Child=source});
        }
    }
}
