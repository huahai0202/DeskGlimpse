using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using Microsoft.Win32.SafeHandles;

// Flydigi 3.4.9.5 XInputDataManager.GetDeviceInfo / HandleGamePadInfo.
// This client never installs or starts a driver. The filter owns a single port.
internal static class VaderXbox {
    const int MessageSize=64, ReportOffset=32; // 16-byte header, 8 reserved, 8 pipe handle
    const int Pending=unchecked((int)0x800703e5);
    const uint CanWrite=0xc07fe008, Send=0xc07fe004;

    internal static byte[] Query() {
        // GamePadInfo: 15 bytes including the modulo-256 sum of bytes 0..13.
        var request=new byte[15];
        request[0]=0xa5; request[1]=0x10; request[14]=0xb5;
        return request;
    }
    internal static int? Decode(byte[] message,int length,out bool externalPower) {
        externalPower=false;
        if(message==null || length!=MessageSize || message.Length<length)return null;
        int p=ReportOffset;
        if(message[p+14]!=0xa5 || message[p+15]!=0x10)return null;
        int model=message[p+16];
        if(model!=85 && model!=91 && model!=105)return null; // F4, F4ACC, F4_JL
        int raw=message[p+23];
        // Model 91 also reports whole bars. Keep zero (missing) and
        // unverified status codes out of this conversion.
        if(model==91 && raw>=1 && raw<=5) {
            // F4ACC: index 25 changed 1 -> 0 -> 1 on unplug/replug at four bars.
            // This indicates a cable, not a measurement of charging current.
            externalPower=message[p+25]==1;
            return Gamepad.BarPercent(model, raw);
        }
        // Reject missing values rather than treating them as empty/full.
        if(raw<98 || raw>114)return null;
        return (raw-98)*100/16;
    }

    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
    static extern SafeFileHandle CreateFile(string path,uint access,uint share,IntPtr security,
                                            uint disposition,uint flags,IntPtr template);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool DeviceIoControl(SafeFileHandle file,uint control,byte[] input,int size,
                                      [Out] byte[] output,int capacity,out int returned,IntPtr ov);
    [DllImport("fltlib.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
    static extern int FilterConnectCommunicationPort(string name,uint options,IntPtr context,
                                      ushort length,IntPtr security,out SafeFileHandle port);
    [DllImport("fltlib.dll",ExactSpelling=true)]
    static extern int FilterGetMessage(SafeFileHandle port,IntPtr buffer,int length,IntPtr ov);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool GetOverlappedResult(SafeFileHandle port,IntPtr ov,out int count,bool wait);
    [DllImport("kernel32.dll")]
    static extern bool CancelIoEx(SafeFileHandle port,IntPtr ov);

    internal static int? TryRead(out string reason,out bool externalPower) {
        externalPower=false;
        reason="飞智 Xbox 过滤驱动未运行或不可用";
        if(!Environment.Is64BitProcess)return null;
        try {
            using(var file=CreateFile(@"\\.\XboxFilter",0xc0000000,0,IntPtr.Zero,3,0x80,IntPtr.Zero)) {
                if(file.IsInvalid) {
                    int error=Marshal.GetLastWin32Error();
                    if(error==5)reason="飞智驱动拒绝访问";
                    if(error==32)reason="飞智驱动正在被其他程序使用";
                    return null;
                }
                SafeFileHandle port;
                reason="无法连接飞智驱动消息端口";
                int hr=FilterConnectCommunicationPort(@"\XboxFilterPort",0,IntPtr.Zero,0,IntPtr.Zero,out port);
                if(hr!=0) {
                    if(hr==unchecked((int)0x80070005))reason="驱动消息端口拒绝访问，请以管理员身份运行小组件。";
                    return null;
                }
                using(port) {
                    int count;
                    byte[] ready=new byte[4];
                    reason="飞智驱动尚未连接接收器，请重新插入接收器";
                    if(!DeviceIoControl(file,CanWrite,null,0,ready,4,out count,IntPtr.Zero) ||
                       BitConverter.ToInt32(ready,0)==0)return null;
                    reason="未收到匹配的黑武士 4 电量回复";
                    return Receive(file,port,out externalPower);
                }
            }
        } catch(DllNotFoundException) {return null;}
          catch(EntryPointNotFoundException) {return null;}
    }

    static int? Receive(SafeFileHandle file,SafeFileHandle port,out bool externalPower) {
        externalPower=false;
        // Queue the receive before sending. Ignore ordinary controller input.
        using(var done=new ManualResetEvent(false)) {
            int size=Marshal.SizeOf(typeof(NativeOverlapped));
            IntPtr memory=Marshal.AllocHGlobal(size+MessageSize);
            IntPtr buffer=IntPtr.Add(memory,size);
            byte[] zero=new byte[size+MessageSize], message=new byte[MessageSize];
            bool pending=false, sent=false;
            int count;
            try {
                var timer=Stopwatch.StartNew();
                while(timer.ElapsedMilliseconds<450) {
                    done.Reset();
                    Marshal.Copy(zero,0,memory,zero.Length);
                    Marshal.WriteIntPtr(memory,size-IntPtr.Size,done.SafeWaitHandle.DangerousGetHandle());
                    int hr=FilterGetMessage(port,buffer,MessageSize,memory);
                    pending=hr==Pending;
                    if(hr!=0 && !pending)return null;
                    if(!sent) {
                        var cmd=Query();
                        if(!DeviceIoControl(file,Send,cmd,cmd.Length,null,0,out count,IntPtr.Zero))return null;
                        sent=true;
                    }
                    if(pending && !done.WaitOne(Math.Max(0,450-(int)timer.ElapsedMilliseconds)))return null;
                    bool ok=GetOverlappedResult(port,memory,out count,true);
                    pending=false;
                    if(!ok)return null;
                    Marshal.Copy(buffer,message,0,MessageSize);
                    int? value=Decode(message,count,out externalPower);
                    if(value.HasValue)return value;
                }
                return null;
            } finally {
                if(pending) {
                    CancelIoEx(port,memory);
                    GetOverlappedResult(port,memory,out count,true);
                }
                Marshal.FreeHGlobal(memory);
            }
        }
    }
}
