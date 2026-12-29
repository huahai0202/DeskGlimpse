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
    public bool Warnings=true, PriorityPulse=true, Cooling=true, RainChart=true;
    public int CoolingDegrees=5;
    internal bool BackgroundWeather {get {return Alerts || Cooling || Warnings;}}
    internal bool MinuteForecast {get {return Alerts || RainChart;}}
    internal bool SameForecast(Preferences other) {
        return SameSource(other) && Daily==other.Daily && Alerts==other.Alerts &&
            Cooling==other.Cooling && RainChart==other.RainChart;
    }
    public string Coordinates {get{return Lat.ToString("F5",CultureInfo.InvariantCulture)+","+Lon.ToString("F5",CultureInfo.InvariantCulture);}}
    // Store only a per-user DPAPI payload. No unprotected credential is serialized.
    public string ApiHost, ProtectedKey;
    internal bool Configured { get { return QWeather.ValidHost(ApiHost) && !String.IsNullOrEmpty(ProtectedKey); } }
    internal bool SameSource(Preferences other) {
        return Coordinates == other.Coordinates && ApiHost == other.ApiHost && ProtectedKey == other.ProtectedKey;
    }
    public Preferences Copy(){return (Preferences)MemberwiseClone();}
    internal const string RegistrySubKey = @"Software\DeskGlimpse";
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

    internal static readonly Limits DropRange = new Limits(1,20);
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
        if (!DropRange.Contains(CoolingDegrees) || !ScaleRange.Contains(Scale) || !GapRange.Contains(Gap) || !RowGapRange.Contains(RowGap) ||
            !HeadSecondsRange.Contains(HeadSeconds) || !PadSecondsRange.Contains(PadSeconds) ||
            !WeatherMinutesRange.Contains(WeatherMinutes) || !ThresholdRange.Contains(Threshold))
            throw new ArgumentException("设置超出范围，请检查数值。");
    }

    public void Save(){
        Validate();
        using(var m=new MemoryStream()){
            var stored=Copy();
            stored.ApiHost=QWeather.EncodeHost(ApiHost);
            new DataContractJsonSerializer(typeof(Preferences)).WriteObject(m,stored);
            Registry.SetValue(RegistryPath,"OptionsV4",m.ToArray(),RegistryValueKind.Binary);
        }
    }
    // Preserve the original DPAPI payload and its registry type on first launch.
    internal static void ImportLegacySettings(RegistryKey root) {
        using (var source = root.OpenSubKey(@"Software\HeadsetMeter")) {
            if (source == null) return;
            using (var existing = root.OpenSubKey(RegistrySubKey))
                if (existing != null) return;
            using (var target = root.CreateSubKey(RegistrySubKey)) {
                foreach (var name in new[] { "OptionsV4", "OptionsV3", "QWeatherCurrent", "QWeatherRainNotice", "DismissedDrop" }) {
                    var data = source.GetValue(name, null, RegistryValueOptions.DoNotExpandEnvironmentNames);
                    if (data != null) target.SetValue(name, data, source.GetValueKind(name));
                }
            }
        }
    }

    public static Preferences Load(){
        try { ImportLegacySettings(Registry.CurrentUser); }
        catch (Exception ex) { System.Diagnostics.Trace.TraceWarning("Settings migration: {0}", ex.Message); }
        try{
            // Read legacy appearance and device fields without overwriting the old settings.
            var bytes=Registry.GetValue(RegistryPath,"OptionsV4",null) as byte[]
                ?? Registry.GetValue(RegistryPath,"OptionsV3",null) as byte[];
            if(bytes!=null && bytes.Length<=65536)using(var m=new MemoryStream(bytes)){
                var opt=(Preferences)new DataContractJsonSerializer(typeof(Preferences)).ReadObject(m);
                opt.ApiHost=QWeather.DecodeHost(opt.ApiHost);
                // A zero threshold identifies preferences saved before v3.5.
                if(opt.CoolingDegrees==0) {
                    opt.CoolingDegrees=5;
                    opt.Warnings=opt.PriorityPulse=opt.Cooling=opt.RainChart=true;
                }
                opt.Validate();return opt;
            }
        }catch(Exception){}
        return new Preferences();
    }
}
