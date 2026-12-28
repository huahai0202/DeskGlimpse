using System;
using System.Globalization;
using System.IO;
using System.Runtime.Serialization.Json;
using Microsoft.Win32;

public sealed class Preferences {
    public string City="宣州",Font="Segoe UI",Tone="浅色";
    public double Lat=30.94658,Lon=118.7495;
    public bool Motion=true,Clock=true,Weather=true,Audio=true,Pad=true,
        Alerts=true,
        Daily=true,Reverse=false,SwapDevices=false;
    public int Scale=100,Gap=36,RowGap=16,HeadSeconds=15,PadSeconds=5,WeatherMinutes=15,
        Threshold=60;
    public string Coordinates {get{return Lat.ToString("F5",CultureInfo.InvariantCulture)+","+Lon.ToString("F5",CultureInfo.InvariantCulture);}}
    public Preferences Copy(){return (Preferences)MemberwiseClone();}
    internal const string RegistrySubKey = @"Software\HeadsetMeter";
    internal const string RegistryPath = @"HKEY_CURRENT_USER\" + RegistrySubKey;
    // The editor, preview and stored settings must accept exactly the same ranges.
    internal sealed class Limits {
        internal readonly int Min, Max;

        internal Limits(int min, int max) {
            Min = min;
            Max = max;
        }

        internal bool Contains(int value) {
            return value >= Min && value <= Max;
        }
    }

    internal static readonly Limits ScaleRange = new Limits(70, 160);
    internal static readonly Limits GapRange = new Limits(12, 80);
    internal static readonly Limits RowGapRange = new Limits(8, 40);
    internal static readonly Limits HeadSecondsRange = new Limits(5, 300);
    internal static readonly Limits PadSecondsRange = new Limits(3, 120);
    internal static readonly Limits WeatherMinutesRange = new Limits(5, 30);
    internal static readonly Limits ThresholdRange = new Limits(10, 100);

    static readonly char[] InvalidFontCharacters = { '/', '\\', ':', '#' };

    internal static bool ValidFont(string font) {
        return !String.IsNullOrWhiteSpace(font) && font.Length <= 100 &&
            font.IndexOfAny(InvalidFontCharacters) < 0;
    }

    public void Validate() {
        if (!Clock && !Weather && !Audio && !Pad)
            throw new ArgumentException("请至少显示一个桌面模块。");
        if (String.IsNullOrWhiteSpace(City) || City.Length > 30 ||
            !(Lat >= -90 && Lat <= 90 && Lon >= -180 && Lon <= 180))
            throw new ArgumentException("请选择有效的城市。");
        if (!ValidFont(Font)) throw new ArgumentException("请使用本机字体。");
        if (!ScaleRange.Contains(Scale) || !GapRange.Contains(Gap) || !RowGapRange.Contains(RowGap) ||
            !HeadSecondsRange.Contains(HeadSeconds) || !PadSecondsRange.Contains(PadSeconds) ||
            !WeatherMinutesRange.Contains(WeatherMinutes) || !ThresholdRange.Contains(Threshold))
            throw new ArgumentException("设置超出范围，请检查数值。");
    }

    public void Save(){
        Validate();
        using(var m=new MemoryStream()){
            new DataContractJsonSerializer(typeof(Preferences)).WriteObject(m,this);
            Registry.SetValue(RegistryPath,"OptionsV4",m.ToArray(),RegistryValueKind.Binary);
        }
    }
    public static Preferences Load(){
        try{
            // Read legacy appearance and device fields without overwriting the old settings.
            var bytes=Registry.GetValue(RegistryPath,"OptionsV4",null) as byte[]
                ?? Registry.GetValue(RegistryPath,"OptionsV3",null) as byte[];
            if(bytes!=null && bytes.Length<=65536)using(var m=new MemoryStream(bytes)){
                var opt=(Preferences)new DataContractJsonSerializer(typeof(Preferences)).ReadObject(m);
                opt.Validate();return opt;
            }
        }catch(Exception){}
        return new Preferences();
    }
}
