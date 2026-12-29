using System;
using System.IO;
using System.Globalization;
using System.Linq;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;
using Microsoft.Win32;

internal sealed partial class XuanchengWeather {
    internal enum Sky { Unknown, Sun, Moon, PartlySunny, PartlyCloudy, Cloud, Fog, Rain, Snow, Storm, Drizzle, LightRain, HeavyRain, Shower, Downpour, Freezing, Hail, LightSnow, HeavySnow, SnowShower }
    internal readonly int Degrees;
    internal readonly DateTimeOffset Observed;
    internal readonly Sky Icon;
    internal readonly string Description;
    internal string Attribution {get; private set;}
    internal string Warning {get; private set;}
    internal DateTimeOffset Updated {get; private set;}

    // QWeather v1 returns UTC unless localTime is requested. Keep the existing
    // China time convention for the temperature range and persistent reminders.
    static readonly TimeSpan China = TimeSpan.FromHours(8);
    static readonly CultureInfo Invariant = CultureInfo.InvariantCulture;
    static bool Time(string text, out DateTime local) {
        DateTimeOffset stamp;
        local = DateTime.MinValue;
        if (!DateTimeOffset.TryParse(text, Invariant, DateTimeStyles.AssumeUniversal, out stamp)) return false;
        local = stamp.ToOffset(China).DateTime;
        return true;
    }
    static int Round(double n) { return (int)Math.Round(n, MidpointRounding.AwayFromZero); }

    [DataContract] sealed class Measure {
        [DataMember] public double? value { get; set; }
        [DataMember] public string unit { get; set; }
        internal static bool Valid(Measure m) {
            return m != null && m.value >= -90 && m.value <= 65 &&
                (String.IsNullOrEmpty(m.unit) || m.unit=="°C" || m.unit=="C");
        }
    }
    [DataContract] sealed class Condition {
        [DataMember] public string text { get; set; }
        [DataMember] public string code { get; set; }
    }
    [DataContract] sealed class Day {
        [DataMember] public string forecastStartTime { get; set; }
        [DataMember] public Measure temperatureMin { get; set; }
        [DataMember] public Measure temperatureMax { get; set; }
    }
    [DataContract] sealed class Hour {
        [DataMember] public string forecastTime { get; set; }
        [DataMember] public Precipitation precipitation { get; set; }
        [DataMember] public Condition condition { get; set; }
    }
    [DataContract] sealed class Precipitation {
        [DataMember] public double? probability { get; set; }
        [DataMember] public string type { get; set; }
    }
    [DataContract] sealed class Interval {
        [DataMember] public string fxTime { get; set; }
        [DataMember] public string precip { get; set; }
        [DataMember] public string type { get; set; }
    }
    [DataContract] sealed class Metadata {
        [DataMember] public string[] attributions { get; set; }
        [DataMember] public string[] sources { get; set; }
    }
    [DataContract] sealed class Report {
        [DataMember] public Metadata metadata { get; set; }
        [DataMember] public string validTime { get; set; }
        [DataMember] public Measure temperature { get; set; }
        [DataMember] public Condition condition { get; set; }
        [DataMember] public Day[] days { get; set; }
        [DataMember] public Hour[] hours { get; set; }
        [DataMember] public Interval[] minutely { get; set; }
        [DataMember] public string code { get; set; }
        [DataMember] public string updateTime { get; set; }
        [DataMember] public Metadata refer { get; set; }
    }
    readonly Report current;
    Report daily, hourly, minutes;
    DateTimeOffset currentRead, dailyRead, hourlyRead;
    static Report Read(Stream stream) {
        return (Report)new DataContractJsonSerializer(typeof(Report)).ReadObject(stream);
    }
    static Report Read(byte[] bytes) {
        using (var input = new MemoryStream(bytes, false)) return Read(input);
    }
    static Sky Kind(string code) {
        int n;
        if (!int.TryParse(code, out n)) return Sky.Unknown;
        switch (n) {
            case 100: return Sky.Sun;
            case 150: return Sky.Moon;
            case 101: case 102: case 103: return Sky.PartlySunny;
            case 151: case 152: case 153: return Sky.PartlyCloudy;
            case 104: return Sky.Cloud;
            case 300: case 350: return Sky.Shower;
            case 301: case 351: return Sky.Downpour;
            case 302: case 303: return Sky.Storm;
            case 304: return Sky.Hail;
            case 305: case 314: return Sky.LightRain;
            case 306: case 315: case 399: return Sky.Rain;
            case 309: return Sky.Drizzle;
            case 313: return Sky.Freezing;
            case 400: return Sky.LightSnow;
            case 407: case 457: return Sky.SnowShower;
            case 402: case 403: case 409: case 410: return Sky.HeavySnow;
        }
        if (n >= 307 && n <= 318) return Sky.HeavyRain;
        if (n >= 400 && n <= 499) return Sky.Snow;
        if (n >= 500 && n <= 515) return Sky.Fog;
        return Sky.Unknown;
    }

    XuanchengWeather(Report data, DateTimeOffset stamp) {
        current = daily = hourly = minutes = data;
        Observed = Updated = stamp;
        Degrees = Round(data.temperature.value.Value);
        Icon = Kind(data.condition.code);
        Description = data.condition.text ?? "";
        SetAttribution();
    }
    void SetAttribution() {
        Attribution = String.Join(" · ", new[]{current,daily,hourly,minutes}
            .Where(r => r != null).SelectMany(r => new[]{r.metadata,r.refer})
            .Where(m => m != null)
            .SelectMany(m => (m.attributions ?? new string[0]).Concat(m.sources ?? new string[0])).Where(s => !String.IsNullOrWhiteSpace(s)).Distinct());
    }
    internal bool Fresh(DateTimeOffset now) {
        var age = now - Observed;
        return age >= TimeSpan.FromMinutes(-10) && age < TimeSpan.FromMinutes(45);
    }
    internal static XuanchengWeather Parse(Stream stream) {
        var data = Read(stream);
        DateTimeOffset observed;
        if (data == null || !Measure.Valid(data.temperature) || data.condition == null ||
            !DateTimeOffset.TryParse(data.validTime, Invariant, DateTimeStyles.AssumeUniversal, out observed)) return null;
        return new XuanchengWeather(data, observed);
    }
    internal bool TryRange(DateTime local, out int low, out int high) {
        low = high = 0;
        if (daily == null || daily.days == null) return false;
        foreach (var day in daily.days) {
            DateTime start;
            if (day == null || !Time(day.forecastStartTime, out start) || start.Date != local.Date ||
                !Measure.Valid(day.temperatureMin) || !Measure.Valid(day.temperatureMax)) continue;
            low = Round(day.temperatureMin.value.Value);
            high = Round(day.temperatureMax.value.Value);
            return high >= low;
        }
        return false;
    }
    // Refine only eligible hours. A rainfall amount is not a probability.
    string RainPeriod(DateTime local, DateTime hour) {
        if (minutes == null || minutes.minutely == null) return "";
        DateTime first = DateTime.MinValue, until = first;
        bool ended = false;
        foreach (var m in minutes.minutely) {
            DateTime t;
            double mm;
            if (m == null || !Time(m.fxTime, out t) || t.AddMinutes(5) <= local || t < hour) continue;
            if (!Double.TryParse(m.precip, NumberStyles.Float, Invariant, out mm)) continue;
            if (m.type != "rain" || !(mm > 0)) {
                if (first != DateTime.MinValue) { ended = t == until; break; }
                continue;
            }
            if (first == DateTime.MinValue) {
                if (t >= hour.AddHours(1)) break;
                first = t;
            } else if (t != until) break;
            until = t.AddMinutes(5);
        }
        if (first == DateTime.MinValue) return "";
        return first.ToString("M月d日 HH:mm", Invariant) +
            (ended ? "–" + until.ToString("HH:mm", Invariant) : " 起") + " 预计有雨";
    }
    internal string Rain(DateTime local, int threshold, out string key) {
        key = "";
        if (hourly == null || hourly.hours == null) return "";
        var start = local.Date.AddHours(local.Hour);
        foreach (var h in hourly.hours) {
            DateTime at;
            if (h == null || !Time(h.forecastTime, out at) || at < start || at >= start.AddHours(3)) continue;
            var rain = h.precipitation;
            if (rain == null || !(rain.probability >= threshold / 100.0 && rain.probability <= 1) ||
                rain.type == "snow") continue;
            if (String.IsNullOrEmpty(rain.type) && h.condition != null &&
                (h.condition.text ?? "").Contains("雪") && !h.condition.text.Contains("雨")) continue;
            key = at.ToString("yyyyMMddHH", Invariant);
            string period = RainPeriod(local, at);
            if (period != "") return period;
            string what = rain.type == "rain" ? "降雨" : "降水";
            return at.ToString("M月d日 HH时", Invariant) + what + "概率 " + Round(rain.probability.Value*100) + "%";
        }
        return "";
    }

    const string CacheName = "QWeatherCurrent";
    internal static XuanchengWeather ReadFresh(byte[] bytes, DateTimeOffset now) {
        if (bytes == null || bytes.Length == 0 || bytes.Length > 131072) return null;
        try {
            using (var input = new MemoryStream(bytes, false)) {
                var current = Parse(input);
                return current != null && current.Fresh(now) ? current : null;
            }
        } catch (SerializationException) { return null; }
          catch (System.Xml.XmlException) { return null; }
          catch (FormatException) { return null; }
          catch (OverflowException) { return null; }
    }
    internal static XuanchengWeather Cached(Preferences p) {
        if (!p.Configured) return null;
        try {
            var data = Registry.GetValue(Preferences.RegistryPath, CacheName, null) as byte[];
            if (data == null || data.Length > 131104) return null;
            int split = Array.IndexOf(data, (byte)10);
            if (split <= 0 || System.Text.Encoding.ASCII.GetString(data,0,split) != p.Coordinates) return null;
            return ReadFresh(data.Skip(split+1).ToArray(), DateTimeOffset.UtcNow);
        } catch (IOException) { return null; }
          catch (UnauthorizedAccessException) { return null; }
          catch (System.Security.SecurityException) { return null; }
    }
    static void SaveCache(Preferences p, byte[] bytes) {
        var prefix = System.Text.Encoding.ASCII.GetBytes(p.Coordinates + "\n");
        try {
            Registry.SetValue(Preferences.RegistryPath, CacheName, prefix.Concat(bytes).ToArray(), RegistryValueKind.Binary);
        } catch (IOException) {} catch (UnauthorizedAccessException) {} catch (System.Security.SecurityException) {}
    }

    internal static XuanchengWeather Test(Preferences p) {
        var sample = ReadFresh(QWeather.Download(p,QWeather.Path(p,"current")),DateTimeOffset.UtcNow);
        if (sample == null) throw new WeatherError("未收到有效实况，请检查地点或稍后重试。");
        return sample;
    }

    internal static XuanchengWeather Fetch(Preferences p, bool saveCache = true, XuanchengWeather previous = null) {
        if (!p.Configured) return null;
        return Load(p, previous, DateTimeOffset.UtcNow, kind => QWeather.Download(p,QWeather.Path(p,kind)),saveCache);
    }
    static Report Optional(Func<string,byte[]> fetch, string kind) {
        try { return Read(fetch(kind)); }
        catch (WeatherError) {} catch (IOException) {} catch (InvalidDataException) {}
        catch (SerializationException) {} catch (System.Xml.XmlException) {}
        catch (FormatException) {} catch (OverflowException) {}
        return null;
    }
    // Keep successful observations even if one of the forecast products is unavailable.
    internal static XuanchengWeather Load(Preferences p, XuanchengWeather old, DateTimeOffset now,
                                         Func<string,byte[]> fetch, bool saveCache = false) {
        XuanchengWeather result;
        if (old != null && old.Fresh(now) && now - old.currentRead < TimeSpan.FromMinutes(p.WeatherMinutes)) {
            result = new XuanchengWeather(old.current, old.Observed);
            result.currentRead = old.currentRead;
        } else {
            byte[] bytes = fetch("current");
            result = ReadFresh(bytes, now);
            if (result == null) return null;
            if (saveCache) SaveCache(p, bytes);
            result.currentRead = now;
        }
        result.Updated = result.currentRead;
        result.daily = result.hourly = result.minutes = null;
        if (p.Daily || p.Cooling) {
            if (old != null && old.daily != null && now - old.dailyRead < TimeSpan.FromHours(1)) {
                result.daily = old.daily;
                result.dailyRead = old.dailyRead;
            } else {
                result.daily = Optional(fetch,"daily");
                result.dailyRead = now;
            }
            if (result.daily == null || result.daily.days == null) {
                result.daily = null;
                result.Warning = "高低温暂不可用";
            }
        }
        if (p.Alerts) {
            if (old != null && old.hourly != null && now - old.hourlyRead < TimeSpan.FromHours(1)) {
                result.hourly = old.hourly;
                result.hourlyRead = old.hourlyRead;
            } else {
                result.hourly = Optional(fetch,"hourly");
                result.hourlyRead = now;
            }
            if (result.hourly == null || result.hourly.hours == null) {
                result.hourly = null;
                result.Warning = "逐小时预报暂不可用";
            }
        }
        if (p.MinuteForecast) {
            result.minutes = Optional(fetch,"minutely");
            DateTime update;
            if (result.minutes == null || result.minutes.code != "200" || result.minutes.minutely == null ||
                !Time(result.minutes.updateTime, out update) ||
                Math.Abs((now.ToOffset(China).DateTime-update).TotalMinutes) > 20) {
                result.minutes = null;
                result.Warning = result.hourly==null ? "分钟降水暂不可用" : "当前使用逐小时降水预报";
            }
        }
        result.SetAttribution();
        return result;
    }
}
