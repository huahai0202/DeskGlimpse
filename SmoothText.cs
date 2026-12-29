using System;
using System.Globalization;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

// Single-line labels on a layered window cannot rely on subpixel ClearType.
internal sealed class SmoothText : Control {
    const int Samples=4;
    internal int SmallSuffixLength {get;set;}
    internal double MinFitSize {get;set;}
    string text="";
    internal string Text {
        get {return text;}
        set {
            value=value ?? "";
            if(text==value)return;
            text=value;
            AutomationProperties.SetName(this,value);
            InvalidateMeasure();
            InvalidateVisual();
        }
    }

    static SmoothText() {
        ForegroundProperty.OverrideMetadata(typeof(SmoothText),
            new FrameworkPropertyMetadata(Brushes.White,FrameworkPropertyMetadataOptions.AffectsRender));
    }

    void SizeSuffix(FormattedText run,double size) {
        if(SmallSuffixLength>0 && Text.Length>SmallSuffixLength)
            run.SetFontSize(size*.69,Text.Length-SmallSuffixLength,SmallSuffixLength);
    }

    FormattedText Format(double width) {
        var run=new FormattedText(Text,CultureInfo.CurrentUICulture,FlowDirection.LeftToRight,
            new Typeface(FontFamily,FontStyle,FontWeight,FontStretch),FontSize,Foreground,
            VisualTreeHelper.GetDpi(this).PixelsPerDip);
        SizeSuffix(run,FontSize);
        if(MinFitSize>0 && width>0 && run.Width>width){
            double size=Math.Max(MinFitSize,FontSize*(width-.5)/run.Width);
            run.SetFontSize(size);
            SizeSuffix(run,size);
        }
        if(width>0 && run.Width>width) {
            run.MaxTextWidth=width;
            run.MaxLineCount=1;
            run.Trimming=TextTrimming.CharacterEllipsis;
        }
        return run;
    }
    protected override Size MeasureOverride(Size available) {
        if(Text.Length==0)return new Size();
        var run=Format(available.Width);
        double scale=VisualTreeHelper.GetDpi(this).DpiScaleX;
        return new Size(Math.Min(available.Width,Math.Ceiling(run.Width*scale)/scale),run.Height);
    }

    protected override void OnDpiChanged(DpiScale oldDpi,DpiScale newDpi) {
        base.OnDpiChanged(oldDpi,newDpi);
        InvalidateMeasure();
        InvalidateVisual();
    }

    // WPF retains this drawing between changes. Supersample the glyphs
    // at 4x per axis, then composite one bitmap pixel per screen pixel.
    protected override void OnRender(DrawingContext dc) {
        if(Text.Length==0 || ActualWidth<=0 || ActualHeight<=0)return;
        var run=Format(ActualWidth);
        var dpi=VisualTreeHelper.GetDpi(this);
        int width=(int)Math.Round(ActualWidth*dpi.DpiScaleX);
        int height=(int)Math.Round(ActualHeight*dpi.DpiScaleY);
        if(width<1 || height<1)return;
        var visual=new DrawingVisual();
        using(var drawing=visual.RenderOpen())
            drawing.DrawText(run,new Point());
        var large=new RenderTargetBitmap(width*Samples,height*Samples,
            96*dpi.DpiScaleX*Samples,96*dpi.DpiScaleY*Samples,PixelFormats.Pbgra32);
        large.Render(visual);
        var pixels=new TransformedBitmap(large,new ScaleTransform(1.0/Samples,1.0/Samples));
        pixels.Freeze();
        dc.DrawImage(pixels,new Rect(0,0,width/dpi.DpiScaleX,height/dpi.DpiScaleY));
    }
}
