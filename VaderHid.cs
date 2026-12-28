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
            return HidP_GetCaps(metadata,caps)>=0 && caps[1]==0xffa0 && caps[0]==1 && caps[2]==ReportSize && caps[3]==ReportSize;
        } finally {HidD_FreePreparsedData(metadata);}
    }

    const int ReportSize = 32, DeviceInfo = 0xec, QueryTimeoutMs = 400;
    internal static byte[] Query() {
        var request = new byte[ReportSize];
        request[0] = 0x05;
        request[1] = DeviceInfo;
        return request;
    }

    // Ordinary input arrives on the same stream. Only consume a complete
    // device-info response, including the report ID and echoed command.
    internal static Gamepad.Sample Decode(byte[] report, int count) {
        if (report == null || count != ReportSize || report.Length < count ||
            report[0] != 0x04 || report[15] != DeviceInfo || report[11] > 6) return null;
        return Gamepad.Sample.FromHid(report[3], report[11]);
    }

    static bool Wait(Task pending, SafeFileHandle handle, int timeout) {
        if (pending.Wait(timeout)) return true;
        CancelIoEx(handle, IntPtr.Zero);
        try { pending.Wait(100); } catch (AggregateException) { /* cancelled */ }
        return false;
    }

    static Gamepad.Sample ReadLevel(string path) {
        const uint readWrite = 0xc0000000, shareReadWrite = 3, openExisting = 3, overlapped = 0x40000000;
        using (var handle = CreateFile(path, readWrite, shareReadWrite, IntPtr.Zero,
                                       openExisting, overlapped, IntPtr.Zero)) {
            if (handle.IsInvalid || !Matches(handle)) return null;
            using (var stream = new FileStream(handle, FileAccess.ReadWrite, ReportSize, true)) {
                var query = Query();
                var reply = new byte[ReportSize];
                var timer = System.Diagnostics.Stopwatch.StartNew();
                if (!Wait(stream.WriteAsync(query, 0, query.Length), handle, QueryTimeoutMs)) return null;
                while (timer.ElapsedMilliseconds < QueryTimeoutMs) {
                    var read = stream.ReadAsync(reply, 0, reply.Length);
                    int left = Math.Max(1, QueryTimeoutMs - (int)timer.ElapsedMilliseconds);
                    if (!Wait(read, handle, left) || read.Result == 0) return null;
                    var sample = Decode(reply, read.Result);
                    if (sample != null) return sample;
                }
            }
        }
        return null;
    }

    internal static Gamepad.Sample TryRead() {
        var paths = Paths();
        if (paths.Length != 1) return null;
        try {
            // A receiver can miss the first query just after changing modes.
            return ReadLevel(paths[0]) ?? ReadLevel(paths[0]);
        } catch (IOException) {
            return null;
        } catch (UnauthorizedAccessException) {
            return null;
        } catch (AggregateException ex) {
            ex.Handle(e => e is IOException || e is UnauthorizedAccessException || e is OperationCanceledException);
            return null;
        }
    }
}
