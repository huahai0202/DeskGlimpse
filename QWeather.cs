using System;
using System.IO;
using System.Net;
using System.Net.Cache;

using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Globalization;

internal sealed class WeatherError : Exception {
    internal WeatherError(string message) : base(message) {}
}

internal static class QWeather {
    const int TimeoutMs = 8000;
    static readonly string UserAgent = "HeadsetMeter/" +
        typeof(QWeather).Assembly.GetName().Version.ToString(3);

    internal static string NormalizeHost(string value) {
        string host = (value ?? "").Trim().ToLowerInvariant();
        if (host.StartsWith("https://", StringComparison.Ordinal)) host = host.Substring(8);
        return host.TrimEnd('/');
    }

    internal static bool ValidHost(string host) {
        return !String.IsNullOrEmpty(host) && host.Length <= 253 &&
            Regex.IsMatch(host, @"\A(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+qweatherapi\.com\z");
    }

    internal static string EncodeHost(string host) {
        if (String.IsNullOrEmpty(host)) return null;
        if (!ValidHost(host)) throw new ArgumentException("请检查 API Host。");
        return "dpapi:" + Convert.ToBase64String(ProtectedData.Protect(
            Encoding.UTF8.GetBytes(host), null, DataProtectionScope.CurrentUser));
    }
    internal static string DecodeHost(string value) {
        if (ValidHost(value)) return value;
        if (value == null || !value.StartsWith("dpapi:", StringComparison.Ordinal)) return null;
        try {
            return Encoding.UTF8.GetString(ProtectedData.Unprotect(
                Convert.FromBase64String(value.Substring(6)), null, DataProtectionScope.CurrentUser));
        } catch (CryptographicException) { return null; }
          catch (FormatException) { return null; }
    }

    internal static string Protect(string host, string key) {
        if (!ValidHost(host)) throw new ArgumentException("请填写控制台分配的 API Host。");
        if (String.IsNullOrEmpty(key) || !Regex.IsMatch(key, @"\A[A-Za-z0-9._~-]{8,256}\z"))
            throw new ArgumentException("请检查 API Key，粘贴完整密钥。");
        return Convert.ToBase64String(ProtectedData.Protect(Encoding.UTF8.GetBytes(key),
            Encoding.ASCII.GetBytes(host), DataProtectionScope.CurrentUser));
    }

    static string Unprotect(Preferences p) {
        if (!p.Configured) throw new WeatherError("请先填写和风天气 API Host 和 API Key。");
        try {
            return Encoding.UTF8.GetString(ProtectedData.Unprotect(Convert.FromBase64String(p.ProtectedKey),
                Encoding.ASCII.GetBytes(p.ApiHost), DataProtectionScope.CurrentUser));
        } catch (CryptographicException) { throw new WeatherError("本机无法读取密钥，请重新输入。"); }
          catch (FormatException) { throw new WeatherError("密钥已损坏，请重新输入。"); }
    }

    internal static string Path(Preferences p, string kind) {
        string lat = p.Lat.ToString("F2", CultureInfo.InvariantCulture);
        string lon = p.Lon.ToString("F2", CultureInfo.InvariantCulture);
        if (kind == "warning")
            return "/weatheralert/v1/current/" + lat + "/" + lon + "?lang=zh";
        if (kind == "minutely") return "/v7/minutely/5m?location=" + lon + "%2C" + lat + "&lang=zh";
        string suffix = kind == "daily" ? "&days=2" : kind == "hourly" ? "&hours=4" : "";
        return "/weather/v1/" + kind + "/" + lat + "/" + lon + "?lang=zh" + suffix;
    }

    internal static HttpWebRequest Request(Preferences p, string path) {
        string key = Unprotect(p);
        var request = (HttpWebRequest)WebRequest.Create("https://" + p.ApiHost + path);
        request.AllowAutoRedirect = false;
        request.AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate;
        request.Headers["X-QW-Api-Key"] = key;
        request.Timeout = request.ReadWriteTimeout = TimeoutMs;
        request.UserAgent = UserAgent;
        request.CachePolicy = new RequestCachePolicy(RequestCacheLevel.NoCacheNoStore);
        return request;
    }

    internal static byte[] Download(Preferences p, string path) {
        const int limit = 131072;
        var request = Request(p, path);
        try {
            using (var response = (HttpWebResponse)request.GetResponse()) {
                if (response.StatusCode != HttpStatusCode.OK || response.ContentLength > limit)
                    throw new InvalidDataException("Unexpected weather response.");
                using (var stream = response.GetResponseStream()) {
                    return ReadLimited(stream, limit);
                }
            }
        } catch (WebException ex) {
            using (var response = ex.Response as HttpWebResponse) {
                int code = response == null ? 0 : (int)response.StatusCode;
                if (code == 401 || code == 403) throw new WeatherError("认证失败，请检查 Host、密钥和权限。");
                if (code == 429 || code == 402) throw new WeatherError("请求受限，请检查额度。");
                if (code == 404) throw new WeatherError("请检查 API Host 和地点。");
                throw new WeatherError("连接失败，请检查网络和 API Host。");
            }
        }
    }

    internal static byte[] ReadLimited(Stream input, int limit) {
        using (var output = new MemoryStream()) {
            var buffer = new byte[4096];
            int count;
            while ((count = input.Read(buffer, 0, buffer.Length)) > 0) {
                if (output.Length + count > limit)
                    throw new InvalidDataException("Weather response exceeds size limit.");
                output.Write(buffer, 0, count);
            }
            return output.ToArray();
        }
    }
}
