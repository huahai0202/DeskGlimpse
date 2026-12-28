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
            dc.DrawGeometry(Pearl("#FFFFFF","#E0F1FF","#9EBFDF"),Stroke("#F4FBFF",.9),Geometry.Parse(
                "M11,31 A8.1,8.1 0 0 1 10,14.85 A11.5,11.5 0 0 1 32,13.5 A8.8,8.8 0 1 1 33,31 Z"));
            dc.Pop();
            if(sky==Sky.Storm) {
                dc.DrawGeometry(Solid("#FFD35F"),null,Geometry.Parse("M22,22 L14,34 21,34 18,43 30,29 23,29 28,22Z"));
            } else if(sky==Sky.Fog) {
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(6,34),new Point(32,34));
                dc.DrawLine(Stroke("#E3F4FF",2.8),new Point(12,40),new Point(38,40));
            } else if(sky==Sky.Rain || sky==Sky.Snow) {
                for(int x=12;x<=34;x+=11) {
                    int y=x==23 ? 38 : 35;
                    if(sky==Sky.Snow) {
                        var flake=Stroke("#EEFAFF",1.3);
                        for(int k=0;k<3;k++) {
                            double a=k*Math.PI/3;
                            double dx=Math.Sin(a)*3,dy=Math.Cos(a)*3;
                            dc.DrawLine(flake,new Point(x-dx,y-dy),new Point(x+dx,y+dy));
                        }
                    } else {
                        dc.PushTransform(new TranslateTransform(x,y));
                        dc.DrawGeometry(Shade("#BDF5FF","#45B9FF"),null,
                            Geometry.Parse("M0,-3 Q1,3 -1.6,4 A1.8,1.8 0 0 1 -3.6,1.2 Z"));
                        dc.Pop();
                    }
                }
            }
        });
    }
}
