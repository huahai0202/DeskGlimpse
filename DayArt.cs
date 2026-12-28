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
    static RadialGradientBrush Pearl(string bright,string middle,string edge) {
        var b=new RadialGradientBrush {GradientOrigin=new Point(.29,.15),
            Center=new Point(.43,.37),RadiusX=.65,RadiusY=.68};
        b.GradientStops.Add(new GradientStop(ColorOf(bright),0));
        b.GradientStops.Add(new GradientStop(ColorOf(middle),.66));
        b.GradientStops.Add(new GradientStop(ColorOf(edge),1));
        return b;
    }
    static void Sun(DrawingContext dc) {
        var center=new Point(22,22);
        var ray=Stroke("#FFD259",3.1);
        var tip=Stroke("#FFF5AA",1.45);
        for(double i=0;i<60;i+=7.5) {
            dc.DrawLine(ray,Polar(i,15.6),Polar(i,19.1));
            dc.DrawLine(tip,Polar(i,18.3),Polar(i,19.1));
        }
        dc.DrawEllipse(Pearl("#FFFDB5","#FFCF42","#FF8A18"),Stroke("#FFE991",1.1),center,11.9,11.9);
        dc.DrawGeometry(null,Stroke("#AFFEFFFF",1.25),Geometry.Parse("M13.6,17 Q17,11 24,12.5"));
    }
    static void Star(DrawingContext dc,double x,double y,double r) {
        dc.PushTransform(new MatrixTransform(r,0,0,r,x,y));
        dc.DrawGeometry(Brushes.White,null,Geometry.Parse("M0,-1 Q.08,-.1 1,0 Q.08,.1 0,1 Q-.08,.1 -1,0 Q-.08,-.1 0,-1 Z"));
        dc.Pop();
    }
    static void Moon(DrawingContext dc) {
        dc.DrawGeometry(Shade("#FFFCE3","#FFC95F"),Stroke("#FFF3BD",.9),Geometry.Parse(
            "M21,4 A17.8,17.8 0 1 0 39,27 A16.3,16.3 0 0 1 21,4 Z"));
        Star(dc,31,12,6.2);
        Star(dc,24,19,2.8);
        Star(dc,39,19.5,2.2);
    }
    internal static ImageSource Weather(Sky sky,double phase=0) {
        return Draw(delegate(DrawingContext dc) {
            double wave=Math.Sin(phase*2*Math.PI);
            if(sky==Sky.Sun){
                dc.PushTransform(new RotateTransform(45*phase,22,22));
                Sun(dc); dc.Pop();return;
            }
            if(sky==Sky.Moon){
                dc.PushTransform(new RotateTransform(wave*6,22,22));
                Moon(dc);dc.Pop();return;
            }
            if(sky==Sky.Unknown) {
                dc.DrawGeometry(Shade("#FFFFFF","#CCDCE7"),null,Geometry.Parse(
                    "M17,25 L17,9 A5,5 0 0 1 27,9 L27,25 A9,9 0 1 1 17,25Z"));
                dc.DrawLine(Stroke("#248C94",3),new Point(22,13),new Point(22,32));
                dc.DrawEllipse(Solid("#248C94"),null,new Point(22,32),5,5);return;
            }
            bool partly=sky==Sky.PartlySunny||sky==Sky.PartlyCloudy;
            bool storm=sky==Sky.Storm||sky==Sky.Hail;
            bool heavy=sky==Sky.HeavyRain||sky==Sky.Downpour||sky==Sky.HeavySnow;
            bool flurry=sky==Sky.Snow||sky==Sky.LightSnow||sky==Sky.HeavySnow||sky==Sky.SnowShower;
            bool showers=sky==Sky.Shower||sky==Sky.Downpour||sky==Sky.SnowShower;
            if(partly){
                dc.PushTransform(new MatrixTransform(.67,0,0,.67,12,0));
                dc.PushTransform(new RotateTransform(sky==Sky.PartlySunny?phase*45:wave*6,22,22));
                if(sky==Sky.PartlySunny)Sun(dc);else Moon(dc);
                dc.Pop();dc.Pop();
            }
            if(showers){
                dc.PushTransform(new MatrixTransform(.65,0,0,.65,2,0));
                Cloud(dc,false);dc.Pop();
            }
            double dx=(partly?2.1:1.15)*wave;
            dc.PushTransform(new TranslateTransform(dx,partly?8:sky==Sky.Cloud?4:showers?1:-3));
            Cloud(dc,heavy||storm);dc.Pop();
            if(partly||sky==Sky.Cloud)return;
            if(sky==Sky.Fog){
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(6+3*wave,33),new Point(32+3*wave,33));
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(12-3*wave,39),new Point(38-3*wave,39));return;
            }
            if(storm){
                dc.PushOpacity(.68+.32*Math.Pow(Math.Cos(phase*Math.PI*4),10));
                dc.DrawGeometry(Solid("#FFD35F"),Stroke("#FFF2AD",.65),Geometry.Parse("M22,22 L14,34 21,34 18,43 30,29 23,29 28,22Z"));
                dc.Pop();
                if(sky==Sky.Storm)return;
            }
            int n=heavy?5:sky==Sky.LightRain||sky==Sky.LightSnow||storm?2:3;
            for(int i=0;i<n;i++){
                double t=(phase*(flurry?3:heavy?7:5)+i*.37+.23)%1;
                double x=22+(i-(n-1)*.5)*(storm?24:26.0/n);
                double y=30+10*t;
                dc.PushOpacity(.25+.75*Math.Sin(Math.PI*t));
                dc.PushTransform(new TranslateTransform(x+(flurry?Math.Sin(t*Math.PI*2)*1.6:1-3*t),y));
                if(sky==Sky.Drizzle||sky==Sky.Hail||sky==Sky.Freezing&&i!=1){
                    double r=storm?2.8:sky==Sky.Drizzle?1.55:2.2;
                    dc.DrawEllipse(Solid(sky==Sky.Drizzle?"#73DEFF":"#D4F8FF"),null,new Point(),r,r);
                } else if(flurry||sky==Sky.Freezing){
                    for(int k=0;k<3;k++){
                        double a=k*Math.PI/3+t*.9;
                        double r=heavy?2.3:3;
                        double xx=Math.Sin(a)*r,yy=Math.Cos(a)*r;
                        dc.DrawLine(Stroke("#F4FCFF",1.45),new Point(-xx,-yy),new Point(xx,yy));
                    }
                } else if(showers)dc.DrawLine(Stroke("#50C5FF",2.7),new Point(1,-2.6),new Point(-1,2.6));
                else dc.DrawGeometry(Shade("#BAF6FF","#37B2FF"),null,
                    Geometry.Parse("M1,-3 Q2,2 0,3 A1.9,1.9 0 0 1 -2,0 Z"));
                dc.Pop();dc.Pop();
            }
        });
    }
    static void Cloud(DrawingContext dc,bool dark) {
        dc.DrawGeometry(dark?Pearl("#E3F0FA","#95ADCB","#6982A4"):Pearl("#FFFFFF","#E0F1FF","#9EBFDF"),
            Stroke("#F4FBFF",.9),Geometry.Parse(
            "M11,31 A8.1,8.1 0 0 1 10,14.85 A11.5,11.5 0 0 1 32,13.5 A8.8,8.8 0 1 1 33,31 Z"));
    }
}
