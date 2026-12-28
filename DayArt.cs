using System;
using System.Windows;
using System.Windows.Media;
using Sky=XuanchengWeather.Sky;

internal static class DayArt {
    static Color ColorOf(string s) {return (Color)ColorConverter.ConvertFromString(s);}
    static Brush Solid(string s) {return new SolidColorBrush(ColorOf(s));}
    static Brush Shade(string top,string bottom) {
        return new LinearGradientBrush(ColorOf(top),ColorOf(bottom),90);
    }
    static Pen Stroke(string s,double width) {
        return new Pen(Solid(s),width) {StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round};
    }
    static Point Polar(double minutes,double radius) {
        double a=minutes*Math.PI/30;
        return new Point(22+radius*Math.Sin(a),22-radius*Math.Cos(a));
    }
    static ImageSource Draw(Action<DrawingContext> paint) {
        var drawing=new DrawingGroup();
        using(var dc=drawing.Open()) {
            dc.DrawRectangle(Brushes.Transparent,null,new Rect(0,0,44,44));
            paint(dc);
        }
        var image=new DrawingImage(drawing);
        image.Freeze();
        return image;
    }
    internal static ImageSource Clock(DateTime now) {
        return Draw(delegate(DrawingContext dc) {
            var center=new Point(22,22);
            dc.DrawEllipse(null,Stroke("#FAFCFF",2.5),center,18,18);
            dc.DrawLine(Stroke("#FAFCFF",2.7),center,Polar(now.Hour%12*5+now.Minute/12.0,8.5));
            dc.DrawLine(Stroke("#70FFDB",2.4),center,Polar(now.Minute,12));
            dc.DrawEllipse(Solid("#70FFDB"),null,center,1.8,1.8);
        });
    }
    static void Sun(DrawingContext dc) {
        var ray=Stroke("#FFDC74",3);
        for(double i=0;i<60;i+=7.5)dc.DrawLine(ray,Polar(i,15),Polar(i,19.5));
        dc.DrawEllipse(Shade("#FFF8A1","#FF9B21"),Stroke("#FFF1A0",1),new Point(22,22),11.5,11.5);
    }
    static void Moon(DrawingContext dc) {
        dc.DrawGeometry(Shade("#FFFADC","#FFD47B"),null,Geometry.Parse(
            "M 23,4 A 18,18 0 1 0 40,27 A 16,16 0 0 1 23,4 Z"));
        dc.DrawGeometry(Brushes.White,null,Geometry.Parse("M32,6 L34,12 40,14 34,16 32,22 30,16 24,14 30,12Z"));
    }
    internal static ImageSource Weather(Sky sky) {
        return Draw(delegate(DrawingContext dc) {
            if(sky==Sky.Sun){Sun(dc);return;}
            if(sky==Sky.Moon){Moon(dc);return;}
            if(sky==Sky.Unknown) {
                dc.DrawGeometry(Shade("#FFFFFF","#CCDCE7"),null,Geometry.Parse(
                    "M17,25 L17,9 A5,5 0 0 1 27,9 L27,25 A9,9 0 1 1 17,25Z"));
                dc.DrawLine(Stroke("#248C94",3),new Point(22,13),new Point(22,32));
                dc.DrawEllipse(Solid("#248C94"),null,new Point(22,32),5,5);
                return;
            }
            bool partly=sky==Sky.PartlySunny || sky==Sky.PartlyCloudy;
            if(partly) {
                dc.PushTransform(new MatrixTransform(.69,0,0,.69,12,0));
                if(sky==Sky.PartlySunny)Sun(dc);else Moon(dc);
                dc.Pop();
            }
            dc.PushTransform(new TranslateTransform(0,partly ? 8 : sky==Sky.Cloud ? 4 : -2));
            dc.DrawGeometry(Shade("#FFFFFF","#B9D8F0"),Stroke("#F4FBFF",.9),Geometry.Parse(
                "M11,31 A8,8 0 0 1 10.5,15 A11.5,11.5 0 0 1 32.5,14 A8.5,8.5 0 0 1 33,31 Z"));
            dc.Pop();
            if(sky==Sky.Storm) {
                dc.DrawGeometry(Solid("#FFD35F"),null,Geometry.Parse("M22,22 L14,34 21,34 18,43 30,29 23,29 28,22Z"));
            } else if(sky==Sky.Fog) {
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(6,34),new Point(32,34));
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(12,40),new Point(38,40));
            } else if(sky==Sky.Rain || sky==Sky.Snow) {
                for(int x=12;x<=34;x+=11) {
                    int y=x==23 ? 38 : 35;
                    if(sky==Sky.Snow)dc.DrawEllipse(Brushes.White,null,new Point(x,y),2.6,2.6);
                    else dc.DrawLine(Stroke("#71D7FF",3),new Point(x,y-2),new Point(x-2,y+3));
                }
            }
        });
    }
}
