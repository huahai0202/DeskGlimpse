using System;
using System.Linq;
using System.Globalization;
using System.Windows.Controls.Primitives;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using Microsoft.Win32;

internal partial class Widget {
    sealed class Feed {
        internal SignalReport Data;
        internal DateTimeOffset Due,Attempt;
        internal bool Busy,Failed;
    }
    Feed warnings=new Feed();
    readonly StackPanel signals=new StackPanel();
    AlertDetails details;
    string dismissedDrop,signalLayout;
    XuanchengWeather.RainSeries displayedRain;

    void BuildSignals(){
        body.Children.Add(signals);
        if(persistRain)try{dismissedDrop=Registry.GetValue(Preferences.RegistryPath,"DismissedDrop",null) as string;}
            catch(Exception){ /* Continue with session-only dismissal. */ }
    }
    void ToggleAlert(string id){
        if(closing||!options.Weather||!IsVisible||warnings.Data==null)return;
        if(details!=null&&details.SelectedId==id){
            details.Close();
            return;
        }
        if(details==null){
            details=new AlertDetails{Owner=this};
            details.Closed+=delegate{
                details=null;
                // Expiry can close the window inside RefreshSignalView.
                if(!closing)Dispatcher.BeginInvoke(new Action(RefreshSignalView));
            };
        }
        details.SelectAlert(id);
        RefreshSignalView();
        if(details==null)return;
        details.PlaceBelow(this);
        details.Show();
        details.Activate();
    }
    void ResetSignals(Preferences old,Preferences p){
        if(p.Weather&&p.Warnings&&old.SameSource(p))return;
        warnings=new Feed();
        if(details!=null)details.Close();
    }
    async void RefreshSignals(bool manual){
        if(!committed.Warnings)return;
        var feed=warnings;
        var now=DateTimeOffset.UtcNow;
        if(feed.Busy||now>=feed.Attempt&&(manual?now-feed.Attempt<TimeSpan.FromSeconds(30):now<feed.Due))return;
        feed.Busy=true;
        feed.Attempt=now;
        var p=committed;
        try {
            feed.Data=await Task.Run(()=>SignalReport.Fetch(p));
            feed.Failed=false;
        } catch(Exception ex) {
            feed.Failed=true;
            System.Diagnostics.Trace.TraceWarning("Weather feed: {0}",ex.GetType().Name);
        } finally {feed.Busy=false;}
        // A change of city, credentials or switch replaces the feed in ResetSignals.
        if(closing||feed!=warnings)return;
        feed.Due=DateTimeOffset.UtcNow.AddMinutes(5);
        RefreshSignalView();
    }

    double LayoutSignals(double width){
        signals.Width=width;
        signals.Measure(new Size(width,double.PositiveInfinity));
        return signals.DesiredSize.Height;
    }
    void RefreshSignalView(){
        if(signals.Parent==null||closing)return;
        var now=DateTimeOffset.UtcNow;
        var cn=now.UtcDateTime.AddHours(8);
        bool show=options.Weather&&!PreviewingCity;
        var alerts=show&&options.Warnings&&warnings.Data!=null&&now-warnings.Data.ReadAt<TimeSpan.FromDays(1)?warnings.Data.Active(now):new WeatherAlert[0];
        var value=DisplayedWeather;
        string drop=options.Weather&&options.Cooling&&value!=null&&value.Fresh(now)?
            value.CoolingText(cn,options.CoolingDegrees):null;
        string day=options.Coordinates+"|"+cn.AddDays(1).ToString("yyyyMMdd");
        bool stale=warnings.Failed||warnings.Data!=null&&now-warnings.Data.ReadAt>TimeSpan.FromMinutes(12);
        if(details!=null){
            if(alerts.Length==0)details.Close();
            else details.Update(options.City,alerts,warnings.Data,stale,darkInk);
        }
        var series=options.Weather&&options.RainChart&&value!=null&&value.Fresh(now)?value.Intensity(cn):null;
        if(series!=null&&series.Peak<=0)series=null;
        if(dismissedDrop==day)drop=null;
        bool narrow=!options.Audio&&!options.Pad;
        bool pulse=Animate&&options.PriorityPulse;
        var signature=String.Join("|",new[]{darkInk.ToString(),narrow.ToString(),pulse.ToString(),stale.ToString(),
            options.Font,drop,day,details==null?"closed":"open:"+details.SelectedId,
            String.Join(",",alerts.Select(a=>a.id+a.Title+a.Byline))});
        // The other bars or time axis can change even if the maximum stays the same.
        if(signalLayout==signature&&(series==null?displayedRain==null:series.Matches(displayedRain)))return;
        displayedRain=series;
        signalLayout=signature;
        signals.Children.Clear();
        signals.Effect=rangeLine.Effect;
        foreach(var a in alerts.Take(3)){
            string tone=a.Rank==4?Critical:a.Rank==3?(darkInk?"#9C4100":"#FFB455"):
                a.Rank==2?(darkInk?"#805400":"#FFE583"):(darkInk?"#005683":"#90DDFF");
            var icon=new Path{Data=Geometry.Parse("M 7,1 Q 8,-0.5 9,1 L 16,14 Q 16.5,15.5 15,15.5 L 1,15.5 Q -0.5,15.5 0,14 Z M 7,5 L 9,5 8.6,10 7.4,10 Z M 7,11.5 L 9,11.5 9,13.5 7,13.5 Z"),
                Fill=Ink(tone),Width=16,Height=16,VerticalAlignment=VerticalAlignment.Center};
            if(a.Rank>=3&&pulse)Pulse(icon);
            string id=a.id;
            AddSignal(icon,a.Title,tone,stale?"上次获取 · "+a.Byline:a.Byline,narrow,false,
                ()=>ToggleAlert(id),details!=null&&details.SelectedId==id);
        }
        if(alerts.Length>3)AddSignal(null,"另有 "+(alerts.Length-3)+" 条预警",Fore,"",narrow,false,
            ()=>ToggleAlert(null),details!=null&&details.SelectedId==null);
        if(series!=null)AddRainChart(series,narrow);
        if(drop!=null)AddSignal(null,drop,darkInk?"#055577":"#A4E4FF","",narrow,true,delegate{
            dismissedDrop=day;
            if(persistRain)try{Registry.SetValue(Preferences.RegistryPath,"DismissedDrop",day);}
                catch(Exception){ /* Session state still applies. */ }
            RefreshSignalView();
        });
        ArrangeDashboard();
    }
    void AddRainChart(XuanchengWeather.RainSeries series,bool narrow){
        var chart=new StackPanel();
        double peak=series.Peak;
        var title=Text(narrow?13:15,Fore);
        title.Text="未来两小时雨强";
        title.FontWeight=FontWeights.Bold;
        chart.Children.Add(title);
        var bars=new UniformGrid{Rows=1,Columns=series.Rates.Length,Height=narrow?50:72,
            Margin=new Thickness(0,9,0,4)};
        var wet=Gradient("#197FD2","#62C1E9",90);
        wet.Freeze();
        var dry=Ink(darkInk?"#6083A9":"#B2C9E6");
        var gap=Ink(darkInk?"#687583":"#9DAAB7");
        for(int i=0;i<series.Rates.Length;i++){
            double? rate=series.Rates[i];
            var bar=new Border{
                Margin=new Thickness(narrow?1:2,0,narrow?1:2,0),
                CornerRadius=new CornerRadius(narrow?2:3),VerticalAlignment=VerticalAlignment.Bottom,
                Height=rate>0?Math.Max(5,bars.Height*rate.Value/Math.Max(1,peak)):rate.HasValue?3:1,
                Background=rate>0?(Brush)wet:rate.HasValue?dry:gap
            };
            string label=series.Start.AddMinutes(5*i).ToString("HH:mm",CultureInfo.InvariantCulture)+" "+
                XuanchengWeather.RainSeries.RainLevel(rate);
            System.Windows.Automation.AutomationProperties.SetName(bar,label);
            bars.Children.Add(bar);
        }
        chart.Children.Add(bars);
        var axis=new Grid();
        for(int i=0;i<=2;i++){
            var tick=Text(narrow?10:11.5,Muted);
            tick.Text=series.Start.AddHours(i).ToString("HH:mm",CultureInfo.InvariantCulture);
            tick.FontWeight=FontWeights.Normal;
            tick.HorizontalAlignment=i==0?HorizontalAlignment.Left:i==1?HorizontalAlignment.Center:HorizontalAlignment.Right;
            axis.Children.Add(tick);
        }
        chart.Children.Add(axis);
        signals.Children.Add(new Border{Child=chart,Padding=new Thickness(0,6,0,2),
            BorderThickness=new Thickness(0,1,0,0),BorderBrush=Ink(darkInk?"#52334B58":"#48FFFFFF"),
            Margin=new Thickness(0,4,0,0)});
    }

    void AddSignal(UIElement icon,string title,string tone,string meta,bool narrow,bool dismiss,Action click,bool expanded=false){
        var row=new Grid{MinHeight=30,Background=Ink("#01000000"),Cursor=Cursors.Hand};
        Columns(row,icon==null?1:24,0,17);
        if(icon!=null)Cell(row,icon,0);
        var group=new DockPanel{LastChildFill=true,Margin=new Thickness(2,4,2,4)};
        var name=Text(13,tone);
        name.Text=title;
        name.TextWrapping=TextWrapping.Wrap;
        if(narrow||String.IsNullOrEmpty(meta))DockPanel.SetDock(name,Dock.Top);
        group.Children.Add(name);
        if(!String.IsNullOrEmpty(meta)){
            var more=Text(11.5,Muted);
            more.Text=meta;
            more.FontWeight=FontWeights.Normal;
            more.Margin=new Thickness(narrow?0:12,1,0,1);
            more.TextWrapping=TextWrapping.Wrap;
            group.Children.Add(more);
        }
        Cell(row,group,1);
        Cell(row,new Path{Stroke=Ink(Muted),StrokeThickness=1.5,Width=12,Height=12,VerticalAlignment=VerticalAlignment.Center,
            Data=Geometry.Parse(dismiss?"M 2,2 L 10,10 M 10,2 L 2,10":expanded?"M 1,9 L 6,4 11,9":"M 1,4 L 6,9 11,4")},2);
        if(!dismiss)row.MouseLeftButtonDown+=delegate(object sender,MouseButtonEventArgs e){e.Handled=true;};
        row.MouseLeftButtonUp+=delegate(object sender,MouseButtonEventArgs e){e.Handled=true;click();};
        signals.Children.Add(new Border{BorderThickness=new Thickness(0,1,0,0),BorderBrush=Ink(darkInk?"#52334B58":"#48FFFFFF"),
            Margin=new Thickness(0,4,0,0),Child=row});
    }
}
