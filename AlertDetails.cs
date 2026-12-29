using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;

internal sealed class AlertDetails : Window {
    readonly StackPanel panel=new StackPanel{Margin=new Thickness(20,3,20,16)};
    readonly ScrollViewer scroll=new ScrollViewer{VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
    string selected;
    internal void SelectAlert(string id){
        selected=id;
        scroll.ScrollToHome();
    }
    string rendered;
    static readonly Brush Ink=new SolidColorBrush(Color.FromRgb(28,45,64));
    static readonly Brush Muted=new SolidColorBrush(Color.FromRgb(83,103,122));
    internal AlertDetails(){
        Width=406;
        Height=Math.Min(495,SystemParameters.WorkArea.Height-32);
        WindowStartupLocation=WindowStartupLocation.Manual;
        ResizeMode=ResizeMode.CanMinimize;
        ShowInTaskbar=false;
        FontFamily=new FontFamily("Segoe UI, Microsoft YaHei UI");
        Background=Brushes.White;
        Content=scroll;
        scroll.Content=panel;
        PreviewKeyDown+=delegate(object sender,KeyEventArgs e){if(e.Key==Key.Escape)Close();};
    }
    static TextBlock Text(string text,double size,Brush color){
        return new TextBlock{Text=text,Foreground=color,FontSize=size,TextWrapping=TextWrapping.Wrap,
            FontWeight=size>=15?FontWeights.SemiBold:FontWeights.Normal,Margin=new Thickness(0,4,0,1)};
    }
    void Line(string s,double size=13,Brush brush=null){
        if(!String.IsNullOrWhiteSpace(s))panel.Children.Add(Text(s,size,brush??Muted));
    }
    void Heading(string text){
        panel.Children.Add(new Border{BorderBrush=new SolidColorBrush(Color.FromRgb(222,230,237)),
            BorderThickness=new Thickness(0,panel.Children.Count==0?0:1,0,0),
            Margin=new Thickness(0,10,0,0),Padding=new Thickness(0,6,0,0),Child=Text(text,15,Ink)});
    }
    internal void Update(string city,WeatherAlert[] alerts,SignalReport report,bool stale){
        string key=String.Join("|",city,stale,report.ReadAt.Ticks,selected,String.Join(",",alerts.Select(a=>a.id)));
        if(key==rendered)return;
        rendered=key;
        Title=city+" · 气象预警";
        panel.Children.Clear();
        if(stale)Line("预警更新失败，请以当地气象台最新发布为准。",13,Brushes.DarkRed);
        foreach(var a in alerts.OrderByDescending(a=>a.id==selected)){
            Heading(a.headline??a.Title);
            Line(a.Byline,12);
            Line(a.description,13,Ink);
            Line(a.instruction,13,Ink);
        }
        Line(report.Source,11);
    }
}
