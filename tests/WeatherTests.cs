using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Runtime.Serialization.Json;
using System.Collections.Generic;

class WeatherTests {
    static void Check(bool ok, string name) { if (!ok) throw new Exception(name); }
    static byte[] Json(string s) { return Encoding.UTF8.GetBytes(s.Replace('\'','"')); }
    static void Main() {
        var p=new Preferences();
        Check(!p.Configured && XuanchengWeather.Fetch(p)==null,"No query before setup");
        p.ApiHost=QWeather.NormalizeHost(" https://demo.xy.qweatherapi.com/ ");
        Check(QWeather.ValidHost(p.ApiHost),"Account host");
        foreach (var invalid in new[]{"qweatherapi.com","a.qweatherapi.com.other","a.qweatherapi.com:444",
            "invalid@demo.qweatherapi.com","xyz/abc.qweatherapi.com","demo.qweatherapi.com\n"})
            Check(!QWeather.ValidHost(invalid),"Reject invalid API host");
        string testKey=Guid.NewGuid().ToString("N");
        p.ProtectedKey=QWeather.Protect(p.ApiHost,testKey);
        using(var memory=new MemoryStream()) {
            var format=new DataContractJsonSerializer(typeof(Preferences));
            format.WriteObject(memory,p);
            Check(!Encoding.UTF8.GetString(memory.ToArray()).Contains(testKey),"Key in serialized preferences");
            memory.Position=0;
            var loaded=(Preferences)format.ReadObject(memory);
            var request=QWeather.Request(loaded,QWeather.Path(loaded,"current"));
            Check(request.Headers["X-QW-Api-Key"]==testKey && !request.AllowAutoRedirect &&
                !request.RequestUri.AbsoluteUri.Contains(testKey),"Local protection and header authentication");
            loaded.ApiHost="other.qweatherapi.com";
            try { QWeather.Request(loaded,"/"); throw new Exception("Host changed without reauthentication"); }
            catch(WeatherError) {}
        }
        Check(QWeather.Path(p,"current")=="/weather/v1/current/30.95/118.75?lang=zh" &&
            QWeather.Path(p,"minutely").Contains("118.75%2C30.95"),"Coordinate order");
        var now=DateTimeOffset.Parse("2026-12-28T04:05:00Z");
        var hits=new List<string>();
        Func<string,byte[]> source=kind=>{
            hits.Add(kind);
            switch(kind) {
            case "current": return Json("{'metadata':{'attributions':['Source A']},'validTime':'2026-12-28T04:00Z','temperature':{'value':8.6,'unit':'°C'},'condition':{'text':'多云','code':'101'}}");
            case "daily": return Json("{'days':[{'forecastStartTime':'2026-12-27T16:00Z','temperatureMin':{'value':-3},'temperatureMax':{'value':12}}]}");
            case "hourly": return Json("{'hours':[{'forecastTime':'2026-12-28T04:00Z','precipitation':{'probability':0.61,'type':'rain'}}]}");
            case "minutely": return Json("{'code':'200','updateTime':'2026-12-28T12:05+08:00','minutely':["+
                "{'fxTime':'2026-12-28T12:20+08:00','precip':'0.2','type':'rain'},"+
                "{'fxTime':'2026-12-28T12:25+08:00','precip':'0.1','type':'rain'},"+
                "{'fxTime':'2026-12-28T12:30+08:00','precip':'0.0','type':'rain'}]}");
            default:throw new Exception("Unexpected query");
            }
        };
        var sample=XuanchengWeather.Load(p,null,now,source);
        var cn=now.UtcDateTime.AddHours(8);
        int low,high;string key;
        Check(sample.Degrees==9 && sample.Description=="多云" && sample.Attribution=="Source A" &&
            sample.TryRange(cn,out low,out high) && low==-3 && high==12,"Combined QWeather results");
        Check(sample.Rain(cn,60,out key).Contains("12:20–12:30") &&
            sample.Rain(cn,62,out key)=="","Minute window and threshold");
        hits.Clear();
        var second=XuanchengWeather.Load(p,sample,now.AddMinutes(5),source);
        Check(hits.SequenceEqual(new[]{"minutely"}) && second.Updated==sample.Updated,"Separate refresh intervals");
        var partial=XuanchengWeather.Load(p,null,now,k=>k=="minutely"?Json("{'code':'403'}"):source(k));
        Check(partial.Rain(cn,60,out key).Contains("61%") && partial.Degrees==9,"Hourly on unavailable minute product");
        hits.Clear();
        p.Alerts=false;p.Daily=false;p.RainChart=false;p.Cooling=false;
        sample=XuanchengWeather.Load(p,null,now,source);
        Check(hits.SequenceEqual(new[]{"current"}) && sample.Rain(cn,60,out key)=="","Disabled products");
        Console.WriteLine("Host, user-bound key, coordinates, weather, hourly and minute forecasts passed");
    }
}
