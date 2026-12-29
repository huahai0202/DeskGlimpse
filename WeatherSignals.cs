using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;

[DataContract]
internal sealed class WeatherAlert {
    [DataContract] internal sealed class TypeInfo {
        [DataMember] public string code {get;set;}
        [DataMember] public string name {get;set;}
        [DataMember] public string[] supersedes {get;set;}
    }
    [DataMember] public string id {get;set;}
    [DataMember] public string senderName {get;set;}
    [DataMember] public string headline {get;set;}
    [DataMember] public string description {get;set;}
    [DataMember] public string instruction {get;set;}
    [DataMember] public string severity {get;set;}
    [DataMember] public string issuedTime {get;set;}
    [DataMember] public string expireTime {get;set;}
    [DataMember] public TypeInfo eventType {get;set;}
    [DataMember] public TypeInfo messageType {get;set;}
    [DataMember] public TypeInfo color {get;set;}
    internal string ColorCode {get{return color==null?"":color.code??"";}}
    internal int Rank {
        get {
            switch(ColorCode){
                case "red":return 4;
                case "orange":return 3;
                case "yellow":case "amber":return 2;
                case "blue":return 1;
                default:return severity=="extreme"?4:severity=="severe"?3:severity=="moderate"?2:1;
            }
        }
    }
    internal string Title {
        get {
            string name=eventType==null?null:eventType.name;
            string tone=ColorCode=="red"?"红色":ColorCode=="orange"?"橙色":
                ColorCode=="yellow"?"黄色":ColorCode=="blue"?"蓝色":null;
            if(!String.IsNullOrWhiteSpace(name)&&tone!=null)return name+tone+"预警";
            return headline??(name??"气象")+"预警";
        }
    }
    static DateTimeOffset Stamp(string text){
        DateTimeOffset stamp;
        DateTimeOffset.TryParse(text,CultureInfo.InvariantCulture,DateTimeStyles.AssumeUniversal,out stamp);
        return stamp;
    }
    internal DateTimeOffset Issued {get{return Stamp(issuedTime);}}
    internal bool Active(DateTimeOffset now){
        var end=Stamp(expireTime);
        return end==DateTimeOffset.MinValue||end>now;
    }
    internal string Byline {
        get {
            return (senderName??"")+(Issued==DateTimeOffset.MinValue?"":(String.IsNullOrEmpty(senderName)?"":" · ")+
                Issued.ToOffset(TimeSpan.FromHours(8)).ToString("HH:mm")+" 发布");
        }
    }
}

[DataContract]
internal sealed class SignalReport {
    [DataContract] internal sealed class Meta {
        [DataMember] public bool zeroResult {get;set;}
        [DataMember] public string[] attributions {get;set;}
    }
    [DataMember] public Meta metadata {get;set;}
    [DataMember] public WeatherAlert[] alerts {get;set;}
    internal string Source {get{return metadata==null||metadata.attributions==null?null:String.Join(" · ",metadata.attributions);}}
    internal DateTimeOffset ReadAt;
    internal WeatherAlert[] Active(DateTimeOffset now){
        if(alerts==null||metadata!=null&&metadata.zeroResult)return new WeatherAlert[0];
        var all=alerts.Where(a=>a!=null&&!String.IsNullOrEmpty(a.id));
        var retired=new HashSet<string>(all.Where(a=>a.messageType!=null&&a.messageType.supersedes!=null)
            .SelectMany(a=>a.messageType.supersedes));
        return all.Where(a=>!retired.Contains(a.id)&&(a.messageType==null||a.messageType.code!="cancel")&&a.Active(now))
            .OrderByDescending(a=>a.Rank).ThenByDescending(a=>a.Issued).GroupBy(a=>a.id).Select(g=>g.First()).ToArray();
    }
    internal static SignalReport Parse(byte[] data){
        using(var stream=new MemoryStream(data,false)){
            var result=(SignalReport)new DataContractJsonSerializer(typeof(SignalReport)).ReadObject(stream);
            if(result==null||result.alerts==null&&(result.metadata==null||!result.metadata.zeroResult))
                throw new InvalidDataException();
            result.ReadAt=DateTimeOffset.UtcNow;
            return result;
        }
    }
    internal static SignalReport Fetch(Preferences p){
        return Parse(QWeather.Download(p,QWeather.Path(p,"warning")));
    }
}

internal sealed partial class XuanchengWeather {
    internal sealed class RainSeries {
        internal DateTime Start;
        internal readonly double?[] Rates=new double?[24];
        internal double Peak {get{return Rates.Max()??0;}}

        // Display estimate for a five-minute rate (mm/h). Thresholds adapted from
        // the hourly column of DB3601/T 13-2025, not an official alert classification.
        internal static string RainLevel(double? rate){
            if(!rate.HasValue)return "暂无预报";
            if(rate<=0)return "无雨";
            if(rate<.1)return "零星小雨";
            if(rate<1)return "小雨";
            if(rate<5)return "中雨";
            if(rate<15)return "大雨";
            if(rate<30)return "暴雨";
            if(rate<50)return "大暴雨";
            return "特大暴雨";
        }

        internal bool Matches(RainSeries other){
            return other!=null&&Start==other.Start&&Rates.SequenceEqual(other.Rates);
        }
    }
    internal RainSeries Intensity(DateTime cn){
        DateTime at;
        if(minutes==null||minutes.minutely==null||!Time(minutes.updateTime,out at)||
            Math.Abs((cn-at).TotalMinutes)>20)return null;
        var series=new RainSeries{Start=cn.Date.AddMinutes(5*Math.Floor(cn.TimeOfDay.TotalMinutes/5))};
        foreach(var m in minutes.minutely){
            DateTime t;
            double mm;
            if(m==null||!Time(m.fxTime,out t)||!Double.TryParse(m.precip,NumberStyles.Float,Invariant,out mm)
                ||!(mm>=0&&mm<10000))continue;
            int index=(int)Math.Floor((t-series.Start).TotalMinutes/5);
            if(index<0||index>=series.Rates.Length)continue;
            // Each five-minute accumulation converts to an equivalent hourly rate.
            if(mm==0||m.type=="rain")series.Rates[index]=mm*12;
            else if(m.type=="snow")series.Rates[index]=0;
        }
        return series.Rates.Any(v=>v.HasValue)?series:null;
    }
    internal string CoolingText(DateTime cn,int threshold){
        int low,today,tomorrow;
        if(!TryRange(cn,out low,out today)||!TryRange(cn.AddDays(1),out low,out tomorrow)||today-tomorrow<threshold)return null;
        return "明日降温 "+(today-tomorrow)+"°C    最高温 "+today+"° → "+tomorrow+"°";
    }
}
