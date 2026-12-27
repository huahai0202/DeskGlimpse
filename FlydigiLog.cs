using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;
using Microsoft.Win32;

// Space Station 3.4.9.5, FDGMonitorService. Only the XInput info callback
// confirms a new measurement. Other messages can repeat the cached dictionary.
internal static class FlydigiLog {
    const string Marker="CallBack-- XInput Mode Read gamehandle info(JSON)";
    const int Limit=256*1024;

    internal static int? Parse(string line, DateTime now, out DateTime measured) {
        measured=DateTime.MinValue;
        int pos=line.IndexOf(Marker,StringComparison.Ordinal);
        // FLog writes DateTime.Now.ToString() + ":" + "yyyy-MM-dd hh:mm:ss fff ".
        // Use the first timestamp to disambiguate the 12-hour clock.
        int sep=pos-25;
        DateTime local;
        if(sep<=0 || line[sep]!=':' ||
           !DateTime.TryParse(line.Substring(0,sep),CultureInfo.CurrentCulture,
                              DateTimeStyles.None,out local)) return null;
        measured=local.ToUniversalTime();
        if(measured>now || now-measured>TimeSpan.FromMinutes(5)) return null;
        int start=line.IndexOf('{',pos+Marker.Length);
        if(start<0 || line.Length-start>Limit) return null;
        try {
            var json=new JavaScriptSerializer { MaxJsonLength=Limit, RecursionLimit=32 };
            var devices=json.DeserializeObject(line.Substring(start)) as Dictionary<string,object>;
            if(devices==null || devices.Count!=1) return null;
            foreach(object item in devices.Values) {
                var device=item as Dictionary<string,object>;
                object id,percent;
                if(device==null || !device.TryGetValue("DeviceId",out id) || !(id is int) ||
                   !device.TryGetValue("BatteryPercent",out percent) || !(percent is int)) return null;
                // GameHandleListDic lists F4, F4ACC and the later F4 revision.
                if((int)id!=85 && (int)id!=91 && (int)id!=105) return null;
                int value=(int)percent;
                // The service maps 98..114 to 17 truncated percentage values.
                for(int i=0;i<=16;i++) if(i*100/16==value) return value;
            }
        } catch(ArgumentException) {} catch(InvalidOperationException) {}
        return null;
    }

    internal static int? ReadFile(string path,DateTime now,out DateTime measured) {
        measured=DateTime.MinValue;
        using(var file=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)) {
            long size=file.Length;
            int count=(int)Math.Min(size,Limit);
            file.Position=size-count;
            var bytes=new byte[count];
            for(int offset=0;offset<count;) {
                int n=file.Read(bytes,offset,count-offset);
                if(n==0)return null;
                offset+=n;
            }
            string tail=Encoding.Default.GetString(bytes).TrimStart('\uFEFF');
            int end=tail.LastIndexOf('\n');
            if(end<0)return null;
            int pos=tail.LastIndexOf(Marker,end,StringComparison.Ordinal);
            if(pos<0)return null;
            int start=tail.LastIndexOf('\n',pos)+1;
            if(start==0 && size>count)return null;
            return Parse(tail.Substring(start,tail.IndexOf('\n',pos)-start).TrimEnd('\r'),now,out measured);
        }
    }

    internal static int? TryRead(out DateTime measured) {
        measured=DateTime.MinValue;
        try {
            string image=Registry.GetValue(@"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\FDGMonitorService",
                                          "ImagePath",null) as string;
            if(String.IsNullOrWhiteSpace(image))return null;
            image=image.Trim().Trim('"');
            if(image.Length<4 || image[1]!=':' || image[2]!='\\' ||
               !String.Equals(Path.GetFileName(image),"GameControllerService.exe",StringComparison.OrdinalIgnoreCase))
                return null;
            string dir=Path.Combine(Path.GetDirectoryName(image),"logs");
            DateTime now=DateTime.UtcNow;
            string newest=null;
            DateTime last=now.AddMinutes(-5);
            foreach(string prefix in new[]{"servers_log_","servers_logs_"}) {
                foreach(var file in new DirectoryInfo(dir).EnumerateFiles(prefix+"????-??-??.txt")) {
                    if(file.LastWriteTimeUtc>last) { newest=file.FullName; last=file.LastWriteTimeUtc; }
                }
            }
            if(newest!=null)return ReadFile(newest,now,out measured);
        } catch(Exception) { /* Optional service missing, inaccessible or changing logs. */ }
        return null;
    }
}
