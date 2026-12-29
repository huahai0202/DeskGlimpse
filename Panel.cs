using System;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Effects;
using System.Windows.Shapes;

internal partial class Widget {
    string forecastError;
    void UpdateWeatherStatus() {
        string status=!committed.Configured ? "尚未配置" : forecastError;
        if (String.IsNullOrEmpty(status))
            status=weather==null ? "等待实况" : "上次更新 "+weather.Updated.ToOffset(TimeSpan.FromHours(8)).ToString("HH:mm")+
                (weather.Warning==null ? "" : "\n"+weather.Warning);
        var dialog=settings as Settings;
        if(dialog!=null)dialog.WeatherStatus=status;
        AutomationProperties.SetHelpText(weatherRow,"和风天气 · "+status);
    }

    readonly Grid rangeLine=new Grid{Visibility=Visibility.Collapsed,Width=DayWidth,Height=20,VerticalAlignment=VerticalAlignment.Bottom,Margin=new Thickness(0,0,0,.5),Background=Ink("#01FFFFFF")};
    readonly TextBlock lowText=Text(13,"#FFFFFF"),highText=Text(13,"#FFFFFF");
    readonly Ellipse marker=new Ellipse{Width=7,Height=7,Fill=Brushes.White,Stroke=Ink("#9A31485A"),StrokeThickness=1};
    const double RailWidth=54;

    static TextBlock Text(double size,string color){
        return new TextBlock{FontSize=size,FontWeight=FontWeights.SemiBold,Foreground=Ink(color),
            TextTrimming=TextTrimming.CharacterEllipsis,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,2,0,2)};
    }
    static void Cell(Grid g,UIElement e,int column){Grid.SetColumn(e,column);g.Children.Add(e);}
    static void Columns(Grid g,params int[] widths){
        foreach(int w in widths)g.ColumnDefinitions.Add(new ColumnDefinition{Width=w==0?new GridLength(1,GridUnitType.Star):new GridLength(w)});
    }
    // A nearly invisible hit surface keeps the gaps between letters clickable on a layered window.
    readonly Grid rainLine=new Grid{Background=Ink("#01000000"),Margin=new Thickness(0,5,0,4),
        Cursor=System.Windows.Input.Cursors.Hand,Visibility=Visibility.Collapsed};
    readonly Grid rainContent=new Grid{HorizontalAlignment=HorizontalAlignment.Center,MinHeight=26};
    readonly TextBlock rainText=Text(13,"#FFFFFF");
    readonly Path umbrella=new Path{Data=Geometry.Parse("M10,1 L10,3 M1,11 C1,0 19,0 19,11 Q16,8 13,11 Q10,8 7,11 Q4,8 1,11 Z M10,10 L10,16 A2.5,2.5 0 0 0 15,16"),
        StrokeThickness=1.7,StrokeLineJoin=PenLineJoin.Round,StrokeStartLineCap=PenLineCap.Round,
        StrokeEndLineCap=PenLineCap.Round,Width=20,Height=20,VerticalAlignment=VerticalAlignment.Center};
    readonly Path rainClose=new Path{Data=Geometry.Parse("M1,1 L9,9 M9,1 L1,9"),StrokeThickness=1.6,
        StrokeStartLineCap=PenLineCap.Round,StrokeEndLineCap=PenLineCap.Round,Width=11,Height=11,
        VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Right};
    void BuildRainLine(){
        Columns(rainContent,26,0,24);
        rainText.TextTrimming=TextTrimming.None;
        rainText.TextWrapping=TextWrapping.NoWrap;
        rainText.TextAlignment=TextAlignment.Center;
        Cell(rainContent,umbrella,0);Cell(rainContent,rainText,1);Cell(rainContent,rainClose,2);
        var fit=new Viewbox{Child=rainContent,Stretch=Stretch.Uniform,StretchDirection=StretchDirection.DownOnly};
        rainLine.Children.Add(fit);
        rainLine.MouseLeftButtonDown+=delegate(object sender,System.Windows.Input.MouseButtonEventArgs e){
            e.Handled=true;
            DismissRain();
        };
        body.Children.Add(rainLine);
    }
    double LayoutRainLine(double width){
        bool show=options.Weather&&options.Alerts&&!PreviewingCity&&rain.Message.Length!=0;
        rainLine.Visibility=show?Visibility.Visible:Visibility.Collapsed;
        if(!show)return 0;
        // The window can still be hidden during startup. Reserve the space before its first layout.
        bool narrow=width<260;
        rainLine.Height=narrow?46:26;
        rainText.FontSize=narrow?12:13;
        rainText.Text=narrow ? rain.Message.Replace("时","时\n") : rain.Message+"  ·  出门记得带伞";
        AutomationProperties.SetName(rainLine,rain.Message+"，点击关闭提醒");
        return rainLine.Height+rainLine.Margin.Top+rainLine.Margin.Bottom;
    }

    void BuildRange(){
        mainView.Children.Add(rangeLine);
        lowText.HorizontalAlignment=HorizontalAlignment.Right;
        highText.HorizontalAlignment=HorizontalAlignment.Left;
        var rail=new Canvas{Width=RailWidth,Height=9,VerticalAlignment=VerticalAlignment.Center};
        var band=new Border{Width=RailWidth,Height=4,CornerRadius=new CornerRadius(2),Background=Gradient("#74CFFF","#FFB25D",0)};
        Canvas.SetTop(band,2.5);Canvas.SetTop(marker,1);
        rail.Children.Add(band);rail.Children.Add(marker);
        Columns(rangeLine,0,(int)RailWidth+16,0);
        Cell(rangeLine,lowText,0);Cell(rangeLine,rail,1);Cell(rangeLine,highText,2);
    }
    void RangePalette(){
        var shadowStyle=new DropShadowEffect{Color=darkInk?Colors.White:Color.FromRgb(6,15,25),
            Opacity=.96,ShadowDepth=1,BlurRadius=3.5,Direction=270,RenderingBias=RenderingBias.Quality};
        shadowStyle.Freeze();
        rangeLine.Effect=shadowStyle;
        rainContent.Effect=shadowStyle;
        rainText.Foreground=Ink(Fore);
        rainClose.Stroke=Ink(Muted);
        umbrella.Stroke=Ink(darkInk?"#00648C":"#91E0FF");
        lowText.Foreground=Ink(darkInk?"#075984":"#B9EAFF");
        highText.Foreground=Ink(darkInk?"#863800":"#FFDBA2");
    }
    void ShowRange(bool visible,int low,int high,int current){
        // Use the same baseline as the last device meter, with no extra row.
        if(visible!=(rangeLine.Visibility==Visibility.Visible)){
            rangeLine.Visibility=visible?Visibility.Visible:Visibility.Collapsed;
            weatherRow.Height=visible?46:60;
            weatherRow.Margin=new Thickness(0,0,0,visible?14:0);
            weatherIcon.Width=weatherIcon.Height=visible?40:46;
            degrees.FontSize=visible?25:31;
            city.FontSize=visible?12:12.5;
        }
        if(!visible)return;
        lowText.Text=low.ToString()+"°";
        highText.Text=high.ToString()+"°";
        double ratio=high==low ? .5 : Math.Max(0,Math.Min(1,(current-low)/(double)(high-low)));
        Canvas.SetLeft(marker,ratio*RailWidth-marker.Width/2);
        AutomationProperties.SetName(rangeLine,"最低 "+low+"°，当前 "+current+"°，最高 "+high+"°");
    }
}
