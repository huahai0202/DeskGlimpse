using System;
using System.Globalization;
using Microsoft.Win32;
using System.IO;
using System.Net;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;

// Fixed Xuanzhou District coordinates, no device location or hardware data in the request.
internal sealed class XuanchengWeather {
    const string Url="https://api.open-meteo.com/v1/forecast?latitude=30.94658&longitude=118.7495&current=temperature_2m,weather_code,is_day&timezone=Asia%2FShanghai";
    [DataContract]
    sealed class Response {
        [DataMember(Name="current",IsRequired=true)] public Conditions Current { get; set; }
    }
    [DataContract]
    sealed class Conditions {
        [DataMember(Name="temperature_2m",IsRequired=true)] public double? Temperature { get; set; }
        [DataMember(Name="weather_code")] public int? Code { get; set; }
        [DataMember(Name="is_day")] public int? Day { get; set; }
        [DataMember(Name="time",IsRequired=true)] public string Time { get; set; }
    }
    internal enum Sky { Unknown, Sun, Moon, PartlySunny, PartlyCloudy, Cloud, Fog, Rain, Snow, Storm }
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
        else if((code>=71 && code<=77) || code==85 || code==86) { Icon=Sky.Snow; Description="雪"; }
        else if((code>=51 && code<=67) || (code>=80 && code<=82)) { Icon=Sky.Rain; Description=code>=80 ? "阵雨" : "雨"; }
        else if(code>=95 && code<=99) { Icon=Sky.Storm; Description="雷雨"; }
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
        return new XuanchengWeather(c,observed);
    }
    // Cache only one response for this district, never a history of readings.
    const string CacheKey=@"HKEY_CURRENT_USER\Software\HeadsetMeter";
    const string CacheName="XuanzhouWeather";
    internal static XuanchengWeather ReadFresh(byte[] data,DateTimeOffset now) {
        if(data==null || data.Length==0 || data.Length>8192)return null;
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
    internal static XuanchengWeather Cached() {
        try {
            return ReadFresh(Registry.GetValue(CacheKey,CacheName,null) as byte[],DateTimeOffset.UtcNow);
        } catch(IOException) {return null;}
          catch(UnauthorizedAccessException) {return null;}
          catch(System.Security.SecurityException) {return null;}
    }
    internal static XuanchengWeather Fetch() {
        try {
            if(ServicePointManager.SecurityProtocol!=SecurityProtocolType.SystemDefault)
                ServicePointManager.SecurityProtocol=SecurityProtocolType.Tls12;
            var req=(HttpWebRequest)WebRequest.Create(Url);
            req.AllowAutoRedirect=false;
            req.CachePolicy=new System.Net.Cache.RequestCachePolicy(System.Net.Cache.RequestCacheLevel.NoCacheNoStore);
            req.Timeout=8000;
            req.ReadWriteTimeout=8000;
            req.UserAgent="HeadsetMeter/2.8";
            using(var res=(HttpWebResponse)req.GetResponse())
            using(var input=res.GetResponseStream())
            using(var body=new MemoryStream()) {
                if(res.StatusCode!=HttpStatusCode.OK || res.ContentLength>8192) return null;
                byte[] buffer=new byte[1024];
                int count;
                while((count=input.Read(buffer,0,buffer.Length))>0) {
                    if(body.Length+count>8192) return null;
                    body.Write(buffer,0,count);
                }
                var bytes=body.ToArray();
                var value=ReadFresh(bytes,DateTimeOffset.UtcNow);
                if(value!=null) {
                    try {Registry.SetValue(CacheKey,CacheName,bytes,RegistryValueKind.Binary);}
                    catch(IOException) {}
                    catch(UnauthorizedAccessException) {}
                    catch(System.Security.SecurityException) {}
                }
                return value;
            }
        } catch(WebException ex) {
            if(ex.Response!=null)ex.Response.Close();
            return null;
        }
          catch(IOException) {return null;}
          catch(SerializationException) {return null;}
          catch(System.Xml.XmlException) {return null;}
    }
}
