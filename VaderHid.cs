using System.IO;
using System.Threading.Tasks;
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
using System.Linq;

internal static class VaderHid {
    [DllImport("cfgmgr32.dll", CharSet=CharSet.Unicode)]
    static extern int CM_Get_Device_Interface_List_SizeW(out uint length, ref Guid cls, string id, uint flags);
    [DllImport("cfgmgr32.dll", CharSet=CharSet.Unicode)]
    static extern int CM_Get_Device_Interface_ListW(ref Guid cls, string id, [Out] char[] buffer, uint length, uint flags);
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid cls);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr data);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr data);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr data,[Out] ushort[] caps);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)]
    static extern SafeFileHandle CreateFile(string path,uint access,uint share,IntPtr attr,uint disp,uint flags,IntPtr template);
    [DllImport("hid.dll")] static extern bool HidD_GetProductString(SafeFileHandle h,byte[] buf,int length);
    [DllImport("kernel32.dll")] static extern bool CancelIoEx(SafeFileHandle h,IntPtr overlapped);
    // Device-info only, on the dedicated DInput vendor collection.
    // Protocol notes: github.com/fuyue521/Wireless-Device-Battery-Monitor-CN/blob/main/docs/flydigi_vader4.md
    // A handle exists only during a sample; do not keep the stream open between polls.
    static string[] Paths() {
        Guid cls; HidD_GetHidGuid(out cls);
        uint size;
        if(CM_Get_Device_Interface_List_SizeW(out size,ref cls,null,0)!=0 || size<2)return new string[0];
        char[] buf=new char[size];
        if(CM_Get_Device_Interface_ListW(ref cls,null,buf,size,0)!=0)return new string[0];
        return new string(buf).Split('\0').Where(p=>p.IndexOf(@"hid#vid_04b4&pid_2412&mi_02#",StringComparison.OrdinalIgnoreCase)>=0).ToArray();
    }

    static bool Matches(SafeFileHandle h) {
        var data=new byte[256];
        if(!HidD_GetProductString(h,data,data.Length) ||
           !Gamepad.IsVader(System.Text.Encoding.Unicode.GetString(data).TrimEnd('\0'))) return false;
        IntPtr metadata;
        if(!HidD_GetPreparsedData(h,out metadata))return false;
        try {
            var caps=new ushort[64];
            return HidP_GetCaps(metadata,caps)>=0 && caps[1]==0xffa0 && caps[0]==1 && caps[2]==32 && caps[3]==32;
        } finally {HidD_FreePreparsedData(metadata);}
    }

    internal static int? Decode(byte[] report,int count) {
        if(count!=32 || report.Length<count || report[0]!=0x04 || report[15]!=0xec || report[11]>6) return null;
        return report[11];
    }

    static bool Wait(Task task,SafeFileHandle handle,int timeout) {
        if(task.Wait(timeout)) return true;
        CancelIoEx(handle,IntPtr.Zero);
        try{task.Wait(100);}catch(AggregateException){}
        return false;
    }

    static int? ReadLevel(string path) {
        using(var handle=CreateFile(path,0xc0000000,3,IntPtr.Zero,3,0x40000000,IntPtr.Zero)) {
            if(handle.IsInvalid || !Matches(handle)) return null;
            using(var io=new FileStream(handle,FileAccess.ReadWrite,32,true)) {
                var request=new byte[32];
                request[0]=0x05;request[1]=0xec;
                var reply=new byte[32];
                var sw=System.Diagnostics.Stopwatch.StartNew();
                {
                    if(!Wait(io.WriteAsync(request,0,32),handle,180))return null;
                    io.Flush();
                    long end=sw.ElapsedMilliseconds+210;
                    while(sw.ElapsedMilliseconds<end) {
                        var pending=io.ReadAsync(reply,0,32);
                        if(!Wait(pending,handle,Math.Max(1,(int)(end-sw.ElapsedMilliseconds))))return null;
                        if(pending.Result==0)return null;
                        int? value=Decode(reply,pending.Result);
                        if(value.HasValue)return value;
                    }
                }
            }
        }
        return null;
    }

    static Gamepad.Sample previous;
    static DateTime lastQuery=DateTime.MinValue;
    static string previousId;
    static void Clear() {
        previous=null;previousId=null;lastQuery=DateTime.MinValue;
    }
    internal static Gamepad.Sample TryRead(bool refresh) {
        var physical=AudioDevices.PresentIds("USB").Where(id=>id.StartsWith(@"USB\VID_04B4&PID_2412\"))
                      .Where(id=>Gamepad.IsVader(AudioDevices.BusName(id))).ToArray();
        if(physical.Length==0){Clear();return null;}
        if(physical.Length!=1){Clear();return Gamepad.Sample.FromHid(null);}
        if(previousId!=physical[0]){Clear();previousId=physical[0];}
        DateTime now=DateTime.UtcNow;
        if(previous!=null && (now<previous.When || now-previous.When>=TimeSpan.FromSeconds(60)))previous=null;
        if(previous!=null && now>=lastQuery && now-lastQuery<TimeSpan.FromSeconds(refresh ? 1 : 14))
            return previous;
        lastQuery=now;
        int? level=null;
        try {
            var paths=Paths();
            if(paths.Length!=1){Clear();return Gamepad.Sample.FromHid(null);}
            // Some receivers skip the first reply. Reopen the same verified
            // collection for one retry rather than streaming continuously.
            level=ReadLevel(paths[0]);
            if(!level.HasValue) {
                System.Threading.Thread.Sleep(280);
                level=ReadLevel(paths[0]);
            }
        }catch(IOException){}catch(UnauthorizedAccessException){}catch(AggregateException){}
        if(level.HasValue) previous=Gamepad.Sample.FromHid(level);
        else if(previous!=null) {
            previous.Cached=true;
            // A missing reply never becomes a new reading. Retry on the next tick.
            lastQuery=DateTime.MinValue;
        }
        return previous ?? Gamepad.Sample.FromHid(null);
    }
}
