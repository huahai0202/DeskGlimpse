using System;
using System.IO;
using System.Net;
using System.Net.Cache;

// Both geocoding and forecasts run on a worker thread. Limit even chunked
// responses before handing any untrusted data to the JSON deserializer.
internal static class OpenMeteo {
    const int TimeoutMs = 8000;
    static readonly string UserAgent = "HeadsetMeter/" +
        typeof(OpenMeteo).Assembly.GetName().Version.ToString(3);

    internal static byte[] Download(string url, int limit) {
        if (ServicePointManager.SecurityProtocol != SecurityProtocolType.SystemDefault)
            ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;

        var request = (HttpWebRequest)WebRequest.Create(url);
        request.AllowAutoRedirect = false;
        request.Timeout = request.ReadWriteTimeout = TimeoutMs;
        request.UserAgent = UserAgent;
        request.CachePolicy = new RequestCachePolicy(RequestCacheLevel.NoCacheNoStore);

        try {
            using (var response = (HttpWebResponse)request.GetResponse()) {
                if (response.StatusCode != HttpStatusCode.OK || response.ContentLength > limit)
                    throw new InvalidDataException("Unexpected weather response.");
                using (var stream = response.GetResponseStream()) {
                    return ReadLimited(stream, limit);
                }
            }
        } catch (WebException ex) {
            if (ex.Response != null) ex.Response.Close();
            throw;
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
