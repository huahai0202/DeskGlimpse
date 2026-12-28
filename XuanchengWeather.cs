using System;
using System.Globalization;
using Microsoft.Win32;
using System.IO;
using System.Net;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;

// Weather is requested for the configured city, in China Standard Time.
internal sealed class XuanchengWeather {
    internal static string Url(Preferences p) {
        return "https://api.open-meteo.com/v1/forecast?latitude="+p.Lat.ToString("F5",CultureInfo.InvariantCulture)
             +"&longitude="+p.Lon.ToString("F5",CultureInfo.InvariantCulture)
             +"&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min"
             +"&hourly=precipitation_probability,weather_code&timezone=Asia%2FShanghai&forecast_days=2";
    }
    [DataContract]
    sealed class Forecast {
        [DataMember(Name="time")] public string[] Times { get; set; }
        [DataMember(Name="temperature_2m_max")] public double?[] High { get; set; }
        [DataMember(Name="temperature_2m_min")] public double?[] Low { get; set; }
        [DataMember(Name="precipitation_probability")] public int?[] Probability { get; set; }
        [DataMember(Name="weather_code")] public int?[] Codes { get; set; }
    }
    Forecast daily,hourly;
    static T? At<T>(T?[] a,int i) where T:struct {
        return a!=null&&i>=0&&i<a.Length?a[i]:null;
    }
    internal bool TryRange(DateTime local,out int low,out int high){
        low=high=0;
        if(daily==null||daily.Times==null)return false;
        int i=Array.IndexOf(daily.Times,local.ToString("yyyy-MM-dd",CultureInfo.InvariantCulture));
        double? lo=At(daily.Low,i),hi=At(daily.High,i);
        if(!(lo>=-90&&hi<=65&&hi>=lo))return false;
        low=(int)Math.Round(lo.Value,MidpointRounding.AwayFromZero);
        high=(int)Math.Round(hi.Value,MidpointRounding.AwayFromZero);
        return true;
    }
    internal string Rain(DateTime local,int threshold,out string key){
        key="";
        if(hourly==null||hourly.Times==null)return "";
        var hour=local.Date.AddHours(local.Hour);
        for(int i=0;i<hourly.Times.Length;i++){
            DateTime end;
            if(!DateTime.TryParseExact(hourly.Times[i],"yyyy-MM-dd'T'HH:mm",CultureInfo.InvariantCulture,DateTimeStyles.None,out end)
               ||end<=local||end>hour.AddHours(3))continue;
            int? chance=At(hourly.Probability,i),code=At(hourly.Codes,i);
            if(!(chance>=threshold&&chance<=100)||code>=71&&code<=77||code==85||code==86)continue;
            key=end.ToString("yyyyMMddHH");
            string what=(code>=51&&code<=67||code>=80&&code<=82||code>=95)?"降雨":"降水";
            return end.AddHours(-1).ToString("M月d日 HH时",CultureInfo.InvariantCulture)+what+"概率 "+chance+"%";
        }
        return "";
    }
    [DataContract]
    sealed class Response {
        [DataMember(Name="current",IsRequired=true)] public Conditions Current { get; set; }
        [DataMember(Name="hourly")] public Forecast Hourly { get; set; }
        [DataMember(Name="daily")] public Forecast Daily { get; set; }
    }
    [DataContract]
    sealed class Conditions {
        [DataMember(Name="temperature_2m",IsRequired=true)] public double? Temperature { get; set; }
        [DataMember(Name="weather_code")] public int? Code { get; set; }
        [DataMember(Name="is_day")] public int? Day { get; set; }
        [DataMember(Name="time",IsRequired=true)] public string Time { get; set; }
    }
    internal enum Sky { Unknown, Sun, Moon, PartlySunny, PartlyCloudy, Cloud, Fog, Rain, Snow, Storm, Drizzle, LightRain, HeavyRain, Shower, Downpour, Freezing, LightSnow, HeavySnow, SnowShower, Hail }
    internal readonly int Degrees;
    internal readonly DateTimeOffset Observed;
    internal readonly Sky Icon;
    internal readonly string Description;
    internal bool Fresh(DateTimeOffset now) {
        var age=now-Observed;
        return age>=TimeSpan.FromMinutes(-10) && age<TimeSpan.FromMinutes(45);
    }
    XuanchengWeather(Conditions c,DateTimeOffset observed) {
        Degrees=(int)Math.Round(c.Temperature.Value,MidpointRounding.AwayFromZero);
        Observed=observed;
        bool night=c.Day==0;
        int code=c.Code ?? -1;
        if(code==0 || code==1) { Icon=night ? Sky.Moon : Sky.Sun; Description="晴"; }
        else if(code==2) { Icon=night ? Sky.PartlyCloudy : Sky.PartlySunny; Description="多云"; }
        else if(code==3) { Icon=Sky.Cloud; Description="阴"; }
        else if(code==45 || code==48) { Icon=Sky.Fog; Description="雾"; }
        else if(code==51||code==53||code==55){Icon=Sky.Drizzle;Description="毛毛雨";}
        else if(code==56||code==57||code==66||code==67){Icon=Sky.Freezing;Description="冻雨";}
        else if(code==61){Icon=Sky.LightRain;Description="小雨";}
        else if(code==63){Icon=Sky.Rain;Description="中雨";}
        else if(code==65){Icon=Sky.HeavyRain;Description="大雨";}
        else if(code==80||code==81){Icon=Sky.Shower;Description="阵雨";}
        else if(code==82){Icon=Sky.Downpour;Description="强阵雨";}
        else if(code==71||code==77){Icon=Sky.LightSnow;Description=code==77?"雪粒":"小雪";}
        else if(code==73){Icon=Sky.Snow;Description="中雪";}
        else if(code==75){Icon=Sky.HeavySnow;Description="大雪";}
        else if(code==85||code==86){Icon=Sky.SnowShower;Description="阵雪";}
        else if(code==95){Icon=Sky.Storm;Description="雷雨";}
        else if(code==96||code==99){Icon=Sky.Hail;Description="雷暴冰雹";}
        else { Icon=Sky.Unknown; Description=""; }
    }
    internal static XuanchengWeather Parse(Stream data) {
        var response=(Response)new DataContractJsonSerializer(typeof(Response)).ReadObject(data);
        var c=response==null ? null : response.Current;
        DateTimeOffset observed;
        if(c==null || !c.Temperature.HasValue || double.IsNaN(c.Temperature.Value) ||
           c.Temperature.Value < -60 || c.Temperature.Value > 60 ||
           !DateTimeOffset.TryParseExact(c.Time+"+08:00","yyyy-MM-dd'T'HH:mmzzz",
                CultureInfo.InvariantCulture,DateTimeStyles.None,out observed)) return null;
        return new XuanchengWeather(c,observed){daily=response.Daily,hourly=response.Hourly};
    }
    // Cache only one response for this district, never a history of readings.
    const string CacheName = "XuanzhouWeatherV3";
    const int MaxForecastBytes = 8192;
    internal static XuanchengWeather ReadFresh(byte[] data,DateTimeOffset now) {
        if(data==null || data.Length==0 || data.Length>MaxForecastBytes)return null;
        try {
            using(var input=new MemoryStream(data,false)) {
                var value=Parse(input);
                return value!=null && value.Fresh(now) ? value : null;
            }
        } catch(SerializationException) {return null;}
          catch(System.Xml.XmlException) {return null;}
          catch(FormatException) {return null;}
          catch(OverflowException) {return null;}
    }
    internal static XuanchengWeather Cached(Preferences p) {
        try {
            var data=Registry.GetValue(Preferences.RegistryPath,CacheName,null) as byte[];
            if(data==null||data.Length>MaxForecastBytes+32)return null;
            int split=Array.IndexOf(data,(byte)10);
            if(split<=0||System.Text.Encoding.ASCII.GetString(data,0,split)!=p.Coordinates)return null;
            var json=new byte[data.Length-split-1];
            Array.Copy(data,split+1,json,0,json.Length);
            return ReadFresh(json,DateTimeOffset.UtcNow);
        } catch(IOException) {return null;}
          catch(UnauthorizedAccessException) {return null;}
          catch(System.Security.SecurityException) {return null;}
    }
    internal static XuanchengWeather Fetch(Preferences p, bool saveCache = true) {
        byte[] bytes;
        try {
            bytes = OpenMeteo.Download(Url(p), MaxForecastBytes);
        } catch (WebException) { return null; }
          catch (InvalidDataException) { return null; }
          catch (IOException) { return null; }

        var value = ReadFresh(bytes, DateTimeOffset.UtcNow);
        if (value != null && saveCache) SaveCache(p.Coordinates, bytes);
        return value;
    }

    static void SaveCache(string coordinates, byte[] bytes) {
        var prefix = System.Text.Encoding.ASCII.GetBytes(coordinates + "\n");
        var payload = new byte[prefix.Length + bytes.Length];
        prefix.CopyTo(payload, 0);
        bytes.CopyTo(payload, prefix.Length);
        try {
            Registry.SetValue(Preferences.RegistryPath, CacheName, payload, RegistryValueKind.Binary);
        } catch (IOException) {}
          catch (UnauthorizedAccessException) {}
          catch (System.Security.SecurityException) {}
    }
}
