using System;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

// White in-ear pair, outer profiles. The desktop version uses a darker
// silicone rim and a wider grille so the two materials remain distinct.
internal sealed class EarbudArt {
    readonly DrawingContext g;
    readonly bool compact;
    EarbudArt(DrawingContext dc,bool tiny) {g=dc;compact=tiny;}
    static Color C(string s) {return (Color)ColorConverter.ConvertFromString(s);}
    static Brush B(string s) {return new SolidColorBrush(C(s));}
    static Brush Linear(double angle,params string[] colors) {
        var b=new LinearGradientBrush();
        double a=angle*Math.PI/180.0;
        b.StartPoint=new Point(.5-.5*Math.Cos(a),.5-.5*Math.Sin(a));
        b.EndPoint=new Point(1-b.StartPoint.X,1-b.StartPoint.Y);
        for(int n=0;n<colors.Length;n++)
            b.GradientStops.Add(new GradientStop(C(colors[n]),(double)n/(colors.Length-1)));
        return b;
    }
    static Brush Radial(double x,double y,double rx,double ry,params string[] colors) {
        var b=new RadialGradientBrush {Center=new Point(x,y),GradientOrigin=new Point(x,y),RadiusX=rx,RadiusY=ry};
        for(int n=0;n<colors.Length;n++)
            b.GradientStops.Add(new GradientStop(C(colors[n]),(double)n/(colors.Length-1)));
        return b;
    }
    static Pen Edge(string ink,double width) {
        return ink==null ? null : new Pen(B(ink),width){StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round,LineJoin=PenLineJoin.Round};
    }
    void P(string d,Brush fill,string line=null,double w=1) {g.DrawGeometry(fill,Edge(line,w),Geometry.Parse(d));}
    void S(string d,string line,double w) {P(d,null,line,w);}
    void Oval(double x,double y,double w,double h,Brush fill,string line=null,double stroke=1) {
        g.DrawEllipse(fill,Edge(line,stroke),new Point(x,y),w,h);
    }
    // Outside view. The silicone sleeve sits behind the pearl shell, and the
    // outer face of the stem flows into the housing around the vertical grille.
    void One(bool right) {
        if(right) g.PushTransform(new ScaleTransform(-1,1,200,0));
        g.PushTransform(new RotateTransform(7,122,106));
        string sleeve="M55,51 C22,59 7,85 10,111 C12,135 29,154 49,160 C71,168 93,160 107,143 Q81,77 55,51 Z";
        P(sleeve,Radial(.24,.26,.73,.73,"#FFFFFF","#F6F7FA","#E4E7EC","#C7CBD3","#A8AEB9"),compact?"#ABB3C0":"#CED2DA",compact?2:1);
        g.PushClip(Geometry.Parse(sleeve));
        P("M28,53 C28,105 60,159 105,144 L119,47 Z",Linear(170,"#00D8DDE4","#829CA8BA","#CF7E8BA0"));
        S("M18,117 Q25,146 53,154","#72FFFFFF",1.65);
        g.Pop();
        P("M48,51 Q61,44 82,42 L112,138 Q97,155 77,151 C49,145 26,87 48,51 Z",
          Linear(58,"#E1E4EB","#FFFFFF","#E1E5EB","#B8BECA"),compact?"#ACB5C0":"#CFD3DA",1.15);
        S("M47,61 C38,89 60,140 89,146","#F8FBFF",compact?3:2);
        // Rounded shell with a cool reflected lower edge.
        const string shell="M54,55 C65,23 103,5 136,10 C162,13 182,33 184,59 C187,89 166,120 137,135 C118,145 91,144 75,130 C52,110 43,80 54,55 Z";
        P(shell,Radial(right?.65:.35,.36,.66,.68,"#FFFFFF","#FEFEFF","#F5F6F9","#E1E4EB","#B8BFCA"),compact?"#B2BAC6":"#CBD1DA",compact?1.8:1);
        g.PushClip(Geometry.Parse(shell));
        P("M37,82 C61,137 133,160 188,78 L194,149 L63,155 Z",Linear(87,"#00C1CCD3","#56AFB9C6","#AB8791A0"));
        S("M64,44 Q88,13 136,17","#F8FFFFFF",4.1);
        S("M67,113 C57,99 52,86 54,70","#90FFFFFF",1.9);
        S("M173,39 C193,86 152,125 124,134","#95FBFDFF",1.5);
        P("M76,138 C82,77 82,36 127,34 Q166,33 166,94 L158,144 Z",Radial(.52,.75,.52,.8,"#8C778399","#45748295","#00A0A9AF"));
        g.Pop();

        // Smooth teardrop taper and a small chamfer at the charging contact.
        const string stalk="M92,79 C91,53 101,35 126,34 C151,33 164,49 161,81 L150,228 C149,245 141,252 127,252 C111,252 103,245 102,230 Z";
        P(stalk,Linear(right?180:0,"#B3BDCB","#E7EBF2","#FFFFFF","#FCFDFF","#F5F7FC","#E0E4EB","#ABB3C0"));
        g.PushClip(Geometry.Parse(stalk));
        P("M80,30 H170 V126 H80 Z",Radial(.5,.34,.47,.5,"#FFFFFF","#FFFFFF","#DBF6F8FB","#00EFF1F7"));
        S("M98,66 C99,44 117,33 136,40","#F7FFFFFF",2.2);
        S("M100,86 L109,228 Q110,240 117,243","#B0FFFFFF",1.9);
        S("M153,85 L144,220","#67FFFFFF",1.8);
        P("M98,217 C110,241 142,243 153,220 L153,260 H96 Z",Linear(90,"#00E0E4EA","#56B6BCCA","#BC8A95A2"));
        S("M105,236 Q126,259 148,236","#B9FFFFFF",2);
        g.Pop();
        S("M92,81 L102,230 C103,245 111,252 127,252 C141,252 149,245 150,228 L161,81",
            compact?"#ACB6C4":"#89B6BFCB",compact?2:1.2);
        P("M115,249 Q126,254 138,249 Q128,256 115,249 Z",Linear(0,"#697686","#CBD0D6","#4C535F"));
        if(!compact) {
            S("M146,235 Q139,243 135,245","#CDD2DA",1.5);
            S("M143,240 L140,243","#616C7C",2.1);
        }
        // Elongated capsule microphone with its shallow polished bevel.
        const string vent="M111,71 C110,50 142,50 142,71 L141,103 C140,121 113,121 112,103 Z";
        if(compact) g.PushTransform(new ScaleTransform(1.08,1.02,126,86));
        P(vent,Linear(95,"#0F151D","#20252D","#0B0F16"),"#E3E6EA",3.1);
        if(!compact) {
            var inner=new Rect(113,57.5,27,56);
            g.PushClip(new RectangleGeometry(inner,13.5,13.5));
            g.DrawRectangle(Linear(25,"#191D27","#353943","#13151A"),null,inner);
            for(int j=0;j<25;j++)for(int i=0;i<13;i++)
                Oval(113+2.28*i+1.14*(j%2),58+j*2.26,.77,.77,B("#080A0D"));
            g.Pop();
            S("M113,69 C115,54 137,54 140,69","#B2515C69",1.4);
            S("M112,107 Q126,128 141,107","#B8FFFFFF",1.7);
        }
        if(compact)g.Pop();
        g.Pop();
        if(right) g.Pop();
    }

    internal static BitmapSource Render(int width,bool compact) {
        var dv=new DrawingVisual();
        using(var dc=dv.RenderOpen()) {
            double scale=width/400.0;
            dc.PushTransform(new ScaleTransform(scale,scale));
            var a=new EarbudArt(dc,compact);
            a.One(false);a.One(true);dc.Pop();
        }
        var result=new RenderTargetBitmap(width,(int)(width*.66),96,96,PixelFormats.Pbgra32);
        result.Render(dv);result.Freeze();return result;
    }
}
