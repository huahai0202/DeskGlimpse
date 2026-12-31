using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Collections.Generic;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;

internal partial class Widget {
    internal void TestIntensityRows(XuanchengWeather wet,XuanchengWeather dry,XuanchengWeather snow,XuanchengWeather revised){
        double baseline=Height;
        if(weatherRow.Cursor!=null)throw new Exception("Unexpected clickable weather");
        weather=wet;
        PresentWeather(weather);
        if(signals.Children.Count!=1||Height<=baseline)throw new Exception("Missing intensity");
        var chart=(StackPanel)((Border)signals.Children[0]).Child;
        if(chart.Children.Count!=3||!(chart.Children[0] is TextBlock)||
           ((TextBlock)chart.Children[0]).Text!="未来两小时雨强"||
           !(chart.Children[1] is UniformGrid)||!(chart.Children[2] is Grid))
            throw new Exception("Expected only title, bars and time axis");
        var bars=chart.Children.OfType<UniformGrid>().Single();
        if(!System.Windows.Automation.AutomationProperties.GetName(bars.Children[0]).EndsWith("中雨"))
            throw new Exception("Accessible intensity label");
        var axis=chart.Children.OfType<Grid>().Single();
        var ticks=axis.Children.OfType<TextBlock>().ToArray();
        if(bars.Children.Count!=24||ticks.Length!=3)throw new Exception("24 intervals and three time labels");
        if(((Border)bars.Children[0]).Height!=bars.Height||((Border)bars.Children[1]).Height!=1)
            throw new Exception("Peak and missing rain must look different");
        RefreshSignalView();
        if(!ReferenceEquals(((Border)signals.Children[0]).Child,chart))throw new Exception("Unnecessary rebuild");
        weather=revised;
        PresentWeather(weather);
        var updated=(StackPanel)((Border)signals.Children[0]).Child;
        var newBars=updated.Children.OfType<UniformGrid>().Single();
        if(ReferenceEquals(chart,updated)||((Border)newBars.Children[1]).Height<=3)
            throw new Exception("Changed rates with unchanged peak");
        var alternate=options.Copy();
        alternate.RainChart=false;
        PreviewPreferences(alternate);
        if(signals.Children.Count!=0||Math.Abs(Height-baseline)>1)throw new Exception("Disable intensity");
        PreviewPreferences(committed);
        foreach(var sample in new[]{dry,snow,null}){
            weather=sample;
            PresentWeather(weather);
            if(signals.Children.Count!=0||Math.Abs(Height-baseline)>1)throw new Exception("Dry, snow or unavailable layout");
        }
    }
    internal void TestAlertRows(SignalReport sample){
        double original=Height;
        warnings.Data=sample;
        RefreshSignalView();
        if(signals.Children.Count!=1||Height<=original)throw new Exception("Missing alert line");
        Action<int> clickRow=index=>{
            var row=(Grid)((Border)signals.Children[index]).Child;
            var click=new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice,0,System.Windows.Input.MouseButton.Left){
                RoutedEvent=System.Windows.UIElement.MouseLeftButtonUpEvent};
            row.RaiseEvent(click);
            if(!click.Handled)throw new Exception("Unhandled alert click");
        };
        clickRow(0);
        if(details==null||!details.IsVisible)throw new Exception("Alert details");
        clickRow(0);
        if(details!=null)throw new Exception("Second click should collapse the alert");
        warnings.Data=new SignalReport{ReadAt=sample.ReadAt,alerts=new[]{sample.alerts[0],
            new WeatherAlert{id="second"},new WeatherAlert{id="third"},new WeatherAlert{id="fourth"}}};
        RefreshSignalView();
        clickRow(0);
        var opened=details;
        clickRow(1);
        if(details==null||details!=opened||details.SelectedId!="second")throw new Exception("Switch alert");
        clickRow(3);
        if(details==null||details.SelectedId!=null)throw new Exception("Show all alerts");
        clickRow(3);
        if(details!=null)throw new Exception("Collapse all alerts");
        warnings.Data=sample;
        RefreshSignalView();
        clickRow(0);
        details.UpdateLayout();
        double compact=details.ActualHeight;
        if(compact<=0||compact>=details.MaxHeight)throw new Exception("Short alert should fit its content");
        var longAlert=new WeatherAlert{id="long",description=new string('雨',3000)};
        details.Update("测试",new[]{longAlert,sample.alerts[0]},sample,true);
        details.UpdateLayout();
        var layout=(DockPanel)((Border)details.Content).Child;
        var viewer=layout.Children.OfType<ScrollViewer>().Single();
        if(details.ActualHeight>details.MaxHeight+1||viewer.ScrollableHeight<=0)
            throw new Exception("Long alerts must scroll within the work area");
        viewer.ScrollToEnd();
        viewer.UpdateLayout();
        if(viewer.VerticalOffset<=0)throw new Exception("Cannot scroll alert details");
        RefreshSignalView();
        details.UpdateLayout();
        if(Math.Abs(details.ActualHeight-compact)>1)throw new Exception("Alert should shrink after refresh");
        layout.Children.OfType<DockPanel>().Single().Children.OfType<Button>().Single()
            .RaiseEvent(new System.Windows.RoutedEventArgs(Button.ClickEvent));
        if(details!=null)throw new Exception("Details not released");
        var alternate=options.Copy();
        alternate.Warnings=false;
        PreviewPreferences(alternate);
        if(signals.Children.Count!=0||Math.Abs(Height-original)>1)throw new Exception("Preview hides all rows");
        PreviewPreferences(committed);
        if(signals.Children.Count!=1)throw new Exception("Cancel restores warnings");
        warnings.Data=null;
        RefreshSignalView();
        if(signals.Children.Count!=0||Math.Abs(Height-original)>1)throw new Exception("No leftover space");
    }
}

class SignalsTests {
    static void Check(bool ok,string name){if(!ok)throw new Exception(name);}
    static byte[] Json(string text){return Encoding.UTF8.GetBytes(text.Replace('\'','"'));}
    [STAThread] static void Main(){
        var now=new DateTimeOffset(2026,12,28,8,0,0,TimeSpan.Zero);
        var cn=now.UtcDateTime.AddHours(8);
        var report=SignalReport.Parse(Json(@"{
           'alerts':[
             {'id':'old','color':{'code':'red'}},
             {'id':'expired','expireTime':'2026-12-28T16:00+08:00'},
             {'id':'blue','color':{'code':'blue'}},
             {'id':'orange','messageType':{'code':'update','supersedes':['old']},
              'color':{'code':'orange'},'eventType':{'name':'暴雨'},'senderName':'气象台',
              'issuedTime':'2026-12-28T07:33Z','expireTime':'2026-12-28T08:10Z'},
             {'id':'red','color':{'code':'red'}},
             {'id':'red','color':{'code':'red'}},
             {'id':'bad'},
             {'id':'cancel','messageType':{'code':'cancel','supersedes':['bad']}}
           ]}"));
        var live=report.Active(now);
        Check(String.Join(",",live.Select(a=>a.id))=="red,orange,blue","Cancel/update/deduplicate/rank");
        Check(live[1].Title=="暴雨橙色预警"&&live[1].Byline.Contains("15:33"),"Localized summary");
        Check(report.Active(now.AddMinutes(10)).Length==2,"Expiry");
        Check(!SignalReport.Parse(Json("{'metadata':{'zeroResult':true}}")).Active(now).Any(),"Clear old warnings");
        bool rejected=false;
        try{SignalReport.Parse(Json("{}"));}catch(InvalidDataException){rejected=true;}
        Check(rejected,"Missing data is not an all-clear");
        var p=new Preferences{Daily=false,Alerts=false};
        var requests=new List<string>();
        var w=XuanchengWeather.Load(p,null,now,kind=>{
            requests.Add(kind);
            if(kind=="current")return Json("{'validTime':'2026-12-28T08:00Z','temperature':{'value':10},'condition':{'code':'100'}}");
            if(kind=="daily")return Json(@"{'days':[
                {'forecastStartTime':'2026-12-27T16:00Z','temperatureMin':{'value':-3},'temperatureMax':{'value':12}},
                {'forecastStartTime':'2026-12-28T16:00Z','temperatureMin':{'value':-6},'temperatureMax':{'value':7}}]}");
            return Json(@"{'code':'200','updateTime':'2026-12-28T16:00+08:00','minutely':[
                {'fxTime':'2026-12-28T08:00Z','precip':'0.25','type':'rain'},
                {'fxTime':'2026-12-28T08:10Z','precip':'0.0','type':'rain'},
                {'fxTime':'2026-12-28T08:15Z','precip':'-1','type':'rain'},
                {'fxTime':'2026-12-28T09:55Z','precip':'1','type':'rain'}]}");
        });
        Check(String.Join(",",requests)=="current,daily,minutely","Independent forecast switches");
        Check(w.CoolingText(cn,5)!=null&&w.CoolingText(cn,6)==null&&w.CoolingText(cn.AddDays(1),1)==null,"Drop threshold and rollover");
        var samples=w.Intensity(cn).Rates;
        Check(samples.Length==24&&samples[0]==3&&samples[1]==null&&samples[2]==0&&samples[3]==null&&samples[23]==12,"5 minute rates and gaps");
        Check(w.Intensity(cn.AddMinutes(21))==null,"Stale rain series");
        double?[] rates={null,0,.09,.1,.99,1,4.99,5,14.4,15,29.99,30,49.99,50,80};
        string[] names={"暂无预报","无雨","零星小雨","小雨","小雨","中雨","中雨","大雨","大雨","暴雨","暴雨","大暴雨","大暴雨","特大暴雨","特大暴雨"};
        for(int i=0;i<rates.Length;i++)
            Check(XuanchengWeather.RainSeries.RainLevel(rates[i])==names[i],"Rain level "+rates[i]);
        var series=w.Intensity(cn);
        Check(series.Peak==12&&series.Start==cn&&series.Matches(w.Intensity(cn.AddMinutes(4))),"Chart scale and time grid");
        Check(!series.Matches(w.Intensity(cn.AddMinutes(5))),"Advance by one slot");
        var host="demo.xy.qweatherapi.com";
        var encoded=QWeather.EncodeHost(host);
        Check(!encoded.Contains(host)&&QWeather.DecodeHost(encoded)==host&&QWeather.DecodeHost(host)==host,"Host migration");
        var app=new System.Windows.Application{ShutdownMode=System.Windows.ShutdownMode.OnExplicitShutdown};
        var widget=new Widget(new Preferences{Motion=false,Alerts=false}){Opacity=0,ShowActivated=false};
        widget.Show();
        widget.TestAlertRows(SignalReport.Parse(Json("{'alerts':[{'id':'test','color':{'code':'orange'},'eventType':{'name':'示例'}}]}")));
        var stamp=DateTime.UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ");
        var forecast="{'validTime':'"+stamp+"','temperature':{'value':12},'condition':{'code':'100'},"+
            "'metadata':{'attributions':['https://example.org']},"+
            "'updateTime':'"+stamp+"','minutely':[{'fxTime':'"+stamp+"','precip':'0.25','type':'rain'}]}";
        Func<string,XuanchengWeather> parse=s=>XuanchengWeather.Parse(new MemoryStream(Json(s)));
        var wet=parse(forecast);
        var dry=parse(forecast.Replace("0.25","0"));
        var snow=parse(forecast.Replace("'rain'","'snow'"));
        var next=DateTime.UtcNow.AddMinutes(5).ToString("yyyy-MM-ddTHH:mm:ssZ");
        var revised=parse(forecast.Replace("}]}","}"+
            ",{'fxTime':'"+next+"','precip':'0.1','type':'rain'}]}"));
        widget.TestIntensityRows(wet,dry,snow,revised);
        widget.Close();
        app.Shutdown();
        Console.WriteLine("Weather signal and inline layout tests passed");
    }
}
