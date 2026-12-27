using System;
using System.Globalization;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

// A layered front elevation, drawn in a 400 x 280 design space.
// The compact version exaggerates the controls and omits unreadable microtype.
internal sealed class VaderArt {
    readonly DrawingContext g;
    readonly bool small;
    const string Navy="#253E55";
    static Color C(string hex) { return (Color)ColorConverter.ConvertFromString(hex); }
    static Brush B(string hex) { return new SolidColorBrush(C(hex)); }
    static Brush Grad(double angle,params string[] colors) {
        var b=new LinearGradientBrush();
        double a=angle*Math.PI/180;
        b.StartPoint=new Point(.5-.5*Math.Cos(a),.5-.5*Math.Sin(a));
        b.EndPoint=new Point(1-b.StartPoint.X,1-b.StartPoint.Y);
        for(int i=0;i<colors.Length;i++) b.GradientStops.Add(new GradientStop(C(colors[i]),(double)i/(colors.Length-1)));
        return b;
    }
    static Brush Shade(string inner,string outer,double x,double y,double r) {
        return new RadialGradientBrush(C(inner),C(outer)) {
            Center=new Point(x,y),GradientOrigin=new Point(x,y),RadiusX=r,RadiusY=r
        };
    }
    Pen Edge(string s,double w) {
        return s==null ? null : new Pen(B(s),w) {LineJoin=PenLineJoin.Round,StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round};
    }
    void Path(string data,Brush fill,string line=null,double w=1) {
        g.DrawGeometry(fill,Edge(line,w),Geometry.Parse(data));
    }
    void Solid(string data,string fill) {Path(data,B(fill));}
    void Stroke(string data,string ink,double w) {Path(data,null,ink,w);}
    void O(double x,double y,double r,Brush fill,string line=null,double w=1) {
        g.DrawEllipse(fill,Edge(line,w),new Point(x,y),r,r);
    }
    void Dot(double x,double y,double r,string color) {O(x,y,r,B(color));}
    void Pill(double x,double y,double w,double h,string ink) {
        g.DrawRoundedRectangle(B(ink),null,new Rect(x-w/2,y-h/2,w,h),h*.47,h*.47);
    }
    void Type(string str,double x,double y,double size,string ink,bool serif=false) {
        if(small) return;
        var t=new FormattedText(str,CultureInfo.InvariantCulture,FlowDirection.LeftToRight,
            new Typeface(new FontFamily(serif?"Times New Roman":"Segoe UI"),FontStyles.Normal,
            serif?FontWeights.Normal:FontWeights.Bold,FontStretches.Normal),size,B(ink),1.0);
        g.DrawText(t,new Point(x-t.Width/2,y-t.Height/2));
    }
    void Turn(double a,double x,double y) { g.PushTransform(new RotateTransform(a,x,y)); }
    void Shift(double x,double y) { g.PushTransform(new TranslateTransform(x,y)); }
    void End() {g.Pop();}
    VaderArt(DrawingContext dc,bool compact) {g=dc;small=compact;}
    public static BitmapSource Render(int width,bool compact) {
        var dv=new DrawingVisual();
        using(var dc=dv.RenderOpen()) {
            double s=width/400.0;
            dc.PushTransform(new ScaleTransform(s,s));
            new VaderArt(dc,compact).Draw();
            dc.Pop();
        }
        var bitmap=new RenderTargetBitmap(width,(int)Math.Round(width*.70),96,96,PixelFormats.Pbgra32);
        bitmap.Render(dv);
        bitmap.Freeze();return bitmap;
    }
    const string Body="M102,10 Q200,14 298,10 C319,10 340,21 351,40 C368,70 388,129 395,179 C401,224 398,253 377,268 Q364,278 349,277 C331,276 314,247 293,216 Q280,195 264,195 Q200,193 136,195 Q120,195 107,216 C86,247 69,276 51,277 Q36,278 23,268 C2,253 -1,224 5,179 C12,129 32,70 49,40 C60,21 81,10 102,10 Z";
    void Draw() {
        for(int i=0;i<2;i++) {
            if(i==1)g.PushTransform(new ScaleTransform(-1,1,200,0));
            Path("M49,48 L53,25 C65,14 84,6 102,3 Q117,2 130,14 Z",Grad(90,"#525255","#141416","#070707"),"#242427",1.4);
            Stroke("M57,25 Q74,11 101,6","#828182",1.7);
            if(i==1)End();
        }
        Path(Body,Grad(90,"#FFFFFD","#E5E4DF","#A19F98","#77756F"),"#494949",small?5:2);
        g.PushClip(Geometry.Parse(Body));
        Path("M-8,0 H408 V282 H366 Q351,280 343,265 Q307,209 289,195 Q279,186 260,186 Q200,183 140,186 Q121,186 111,195 Q93,209 57,265 Q49,280 34,282 H-8 Z",
             Shade("#FFFFFF",small?"#E3E0DB":"#B2B0AC",.37,.23,.84));
        for(int i=0;i<2;i++) {
            if(i==1)g.PushTransform(new ScaleTransform(-1,1,200,0));
            Path("M33,28 L67,24 C42,59 4,196 15,235 Q19,260 48,278 L0,277 L-14,152 Z",Grad(8,"#917E7773","#E5FFFFFF","#00FFFFFF"));
            Stroke("M42,273 C59,276 75,229 109,195 Q120,184 143,184","#612A2827",2);
            Stroke("M12,207 C12,161 37,77 55,45 Q71,17 108,14","#AAFFFFFF",small?4:2.2);
            if(i==1)End();
        }
        Path("M130,118 L193,68 Q200,61 207,68 L270,118 L259,121 L200,76 L141,121 Z",Grad(90,"#186F6256","#003D3834"));
        DrawChart();
        DrawSkull();
        CenterPanel();
        Compass();
        if(!small) {
            Type("ASSASSIN'S",328,160,11.8,"#272628",true);
            Type("C R E E D  IV",328,169,7.3,"#29272B",true);
            Type("B L A C K   F L A G",328,177,6.7,"#9D2723",true);
        } else {
            Stroke("M306,160 H351 M316,166 H343","#73332F2A",3);
            Stroke("M310,172 H348","#C79A302D",3);
        }
        End();
        Stroke(Body,"#D0FFFFFF",small?2.6:1.25);
        if(!small) {
            foreach(var q in new[]{new Point(87,80),new Point(252,139),new Point(143,139)}) {
                double outer=q.X==143?41:46;
                var shadow=new RadialGradientBrush(C("#850D0C0B"),C("#000D0C0B"));
                shadow.GradientStops.Insert(1,new GradientStop(C("#50171313"),.69));
                O(q.X+1.2,q.Y+5,outer,shadow);
            }
        }
        Stick(87,80); Stick(252,139);
        Dpad(143,139);
        Button(309,48,"Y"); Button(281,76,"X"); Button(337,76,"B"); Button(309,104,"A");
        Extra(308,137,"C"); Extra(342,120,"Z");
        Pill(200,138,8,2.8,"#FFFFFF");Pill(200,147,8,2.6,"#323239");
        Pill(187,173,19,9,"#272728");Pill(212,173,19,9,"#272728");
        if(!small) {
            O(187,173,2.6,null,"#969596",.8);
            Stroke("M209,173 L212,170 L215,173 V175 H209 Z","#979596",.8);
        }
    }
    void CenterPanel() {
        Path("M127,9 L193,64 Q200,69 207,64 L273,9 Z",Grad(90,"#9F9D97","#FBF6E7","#FFA53F"),"#9E938A",1);
        Path("M133,10 L195,59 Q200,63 205,59 L267,10 Z",Grad(45,"#FCFCFB","#D8D6CD","#F7F6F3"),"#AAA89F",1.2);
        Stroke("M149,30 L195,63 Q200,66 205,63 L251,30","#F1A749",small?6:4);
        Stroke("M149,30 L195,63 Q200,66 205,63 L251,30","#FFFBCE",small?3:2.8);
        Solid("M185,23 L197,27 L195,31 L190,28 L194,37 L191,39 Z M195,37 L201,27 L216,22 L205,37 L203,35 L209,27 L203,30 L198,38 L198,44 L202,37 L204,39 L197,49 Z","#767575");
        for(int i=0;i<2;i++) {
            double x=i==0?153:247;
            Turn(i==0?40:-40,x,49);
            Pill(x,49,27,11.5,"#191819");Pill(x,47.8,25,9,"#484646");
            Type(i==0?"SELECT":"START",x,47.6,5.5,"#D6D3CE");
            End();
        }
    }
    void Stick(double x,double y) {
        Shift(x,y);
        double r=small?38:35;
        Dot(0,2,r+2,"#726A65");
        O(0,0,r,Grad(60,"#F08570","#8B1B16","#DA5041","#5E1514"),"#491616",1.5);
        if(!small) for(int n=0;n<88;n++) {
            Turn(n*360.0/88,0,2);
            Stroke("M-1,-32 L1,-35","#8032160E",.85);
            Stroke("M1,-32 L-1,-35","#8DFFAF8F",.65);
            End();
        }
        O(0,-2,r-2,Grad(55,"#FDAC98","#AB342B","#F0745D","#781B1C"),"#F2A48F",1);
        if(!small) for(int i=0;i<48;i++) {
            Turn(i*7.5,0,-2);
            Stroke(i%4==0?"M0,-33 V-29":"M0,-33 V-31","#772C29",.85);End();
        }
        O(0,-2,small?28:27,Grad(100,"#100E11","#443635","#110E13"),"#63221D",1.2);
        O(0,-5,small?23:24,Grad(70,"#515050","#17171A","#09090B"),"#0D0B0D",1.3);
        if(!small) for(int i=0;i<48;i++) {
            Turn(i*7.5,0,-5);Stroke("M-.6,-28 L.6,-25.1","#695F60",.7);End();
        }
        O(0,-5,19,Grad(55,"#08080B","#1C1C20","#47484B"),"#050609",1.2);
        Stroke("M-15,6 Q-2,21 14,7","#77696769",1.2);
        End();
    }
    void Dpad(double x,double y) {
        Shift(x,y);
        O(0,1,32,Grad(75,"#464446","#121317","#050508"),"#524F50",1.4);
        for(int i=0;i<4;i++) {
            Turn(i*90,0,0);
            Path("M-10,-29 Q0,-32 10,-29 L10,-10 L-10,-10 Z",
                Grad(90,i==0?"#262629":"#3C3C40","#18181B"),"#101012",1.1);
            End();
        }
        Solid("M-10,-10 H10 V10 H-10 Z","#303034");
        if(small) Stroke("M0,-26 V26 M-26,0 H26","#626267",8);
        End();
    }
    void Compass() {
        Shift(309,76);
        O(0,0,41,null,"#8D36485B",small?2:1);
        O(0,0,36,null,"#812A4259",.65);
        if(!small) for(int i=0;i<96;i++){
            Turn(3.75*i,0,0);Stroke(i%3==0?"M0,-40 V-36":"M0,-40 V-38","#95304452",.6);End();
        }
        for(int i=0;i<8;i++) {
            Turn(45*i,0,0);
            Solid(i%2==0?"M0,-20 L3,0 H-3 Z":"M0,-13 L2,0 H-2 Z","#45596D");
            Solid(i%2==0?"M0,-20 V0 H-3 Z":"M0,-13 V0 H-2 Z","#CED1CD"); End();
        }
        Type("N",0,-46,8,Navy);Type("W",-46,0,8,Navy);Type("S",0,46,8,Navy);Type("E",46,0,8,Navy);
        End();
    }
    void Button(double x,double y,string label) {
        Shift(x,y);
        double r=small?14:12.7;
        Dot(0,1,r+1,"#292124");
        O(0,-.6,r-1,Grad(55,"#F79B87","#C74739","#7A1615"),"#651010",1);
        if(!small) {
            Path("M-10,-3 C-6,-16 7,-14 10,-5 Q0,1 -10,-3 Z",Grad(90,"#B0FFFAEB","#23FFE2DC"));
            Stroke("M-9,-5 Q-2,-15 8,-8","#D1FFF6DF",1.1);
            Stroke("M-7,7 Q1,12 8,6","#64FF7660",.9);
            Type(label,0,0,13,"#62211B");Type(label,0,-1.4,13,"#FFE6CE");
        }
        End();
    }
    void Extra(double x,double y,string label) {
        O(x,y,10.6,Grad(50,"#59585B","#131218"),"#101115",1.4);Type(label,x,y,10,"#141318");
    }
    void DrawSkull() {
        Shift(43,191);Turn(14,0,0);
        if(small) g.PushTransform(new ScaleTransform(1.12,1.12));
        Solid("M-24,0 C-29,-13 -23,-32 -3,-34 C12,-36 25,-25 25,-9 L23,-1 L25,5 L18,12 L12,13 L11,21 L6,25 L-8,25 L-13,21 L-14,13 L-21,10 L-25,4 Z",Navy);
        Solid("M-21,-6 C-19,-12 -10,-8 -4,-5 Q-1,-4 -3,1 L-7,7 Q-12,12 -18,5 Q-22,1 -21,-6 Z M21,-6 C19,-12 10,-8 4,-5 Q1,-4 3,1 L7,7 Q12,12 18,5 Q22,1 21,-6 Z M0,2 L5,12 L2,14 L0,12 L-2,14 L-5,12 Z","#FBF8EF");
        Stroke("M-16,11 L-11,10 L-8,13 M16,11 L11,10 L8,13 M-11,17 Q0,21 11,17","#EEF0EC",1.6);
        for(int i=-2;i<=2;i++) Stroke("M"+(i*4)+",17 v10","#ECEAE3",1.45);
        if(!small) {
            Stroke("M-22,-17 Q-14,-33 2,-30 M-19,-16 L-15,-20 M-1,-33 L2,-24 L-3,-21 L1,-16 M19,-18 L22,-8 M-1,-4 L-7,-12 M-5,-4 L-12,-11 M-22,4 L-17,8 M14,13 L12,8","#B8BDBC",.9);
            for(int i=0;i<8;i++) {
                Turn(12*i-44,0,-8);Stroke("M0,-28 L1,-23","#DACDCC",.85);End();
            }
        }
        if(small)End();
        End();End();
    }
    void DrawChart() {
        var ink=small?"#86485E73":"#9344596D";
        g.PushOpacity(small?.87:.85);
        Stroke("M285,199 L398,224 M344,179 L340,252 M294,215 L398,190 M335,251 L395,175 M20,121 L115,133 M4,163 L126,91 M50,57 L65,163",ink,.6);
        Stroke("M301,194 L309,193 L316,197 L323,197 L319,200 L325,202 L326,205 L335,205 L343,212 L339,214 L327,209 L319,209 L314,202 L302,196 Z M346,211 L351,210 L357,214 L362,213 L362,217 L369,218 L372,223 L356,220 L350,218 L347,220 L343,216 Z M373,224 L383,224 L386,227 L375,228 Z M391,230 l3,3 -1,4 3,3 1,6 -5,-5 M327,218 L336,216 L342,219 L334,221 Z M339,252 L348,249 L355,251 L360,247 L357,245 L362,239 L370,237 L374,242 L382,244 L387,243 L395,247 L403,252 M32,76 L39,96 L48,103 L47,116 L44,114 L41,106 L37,107 L31,96 M10,123 L22,126 L26,130 L24,135 L28,145 L36,151 L39,148 L43,154 L48,154 M53,117 L57,119 L61,126 L74,127 L77,133 L80,137 L69,132 L57,131 L55,126 L48,122 L50,119 Z M75,138 L84,134 L89,137 L97,139 L101,143 L92,142 L83,146 L81,142 Z",ink,small?2.9:1.25);
        if(!small) {
            Type("C A R I B B E A N   S E A",356,232,3.7,Navy,true);
            Type("C U B A",64,125,4.3,Navy,true);
            Type("Port Royal",328,225,3.6,Navy,true);
            Type("A T L A N T I C",366,196,4.2,Navy,true);
            var random=new Random(17);
            for(int n=0;n<120;n++) {
                double d=random.NextDouble();
                double x=n<60?302+84*d:40+70*d;
                double y=n<60?190+37*d:111+33*d;
                Dot(x,y+random.Next(-6,7),.32+random.NextDouble()*.59,ink);
            }
        }
        End();
    }
}
