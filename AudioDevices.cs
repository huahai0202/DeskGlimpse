using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Linq;

// Read local Bluetooth connection state and the battery property of audio services.
// Never initiate pairing, discovery or an audio connection.
internal static class AudioDevices
{
    [StructLayout(LayoutKind.Sequential)]
    struct Search {
        public int size, authenticated, remembered, unknown, connected, inquiry;
        public byte timeout;
        public IntPtr radio;
    }

    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    struct Device {
        public int size;
        public ulong address;
        public uint deviceClass;
        public int connected, remembered, authenticated;
        public ulong seen1, seen2, used1, used2;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=248)] public string name;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct PropertyKey {
        public Guid guid;
        public uint index;
    }

    [DllImport("bthprops.cpl", SetLastError=true)]
    static extern IntPtr BluetoothFindFirstDevice(ref Search search, ref Device info);
    [DllImport("bthprops.cpl", SetLastError=true)]
    static extern bool BluetoothFindNextDevice(IntPtr iterator, ref Device info);
    [DllImport("bthprops.cpl")]
    static extern bool BluetoothFindDeviceClose(IntPtr iterator);
    [DllImport("cfgmgr32.dll", CharSet=CharSet.Unicode)]
    static extern int CM_Get_Device_ID_List_SizeW(out uint length, string filter, uint flags);
    [DllImport("cfgmgr32.dll", CharSet=CharSet.Unicode)]
    static extern int CM_Get_Device_ID_ListW(string filter, [Out] char[] buffer, uint length, uint flags);
    [DllImport("cfgmgr32.dll", CharSet=CharSet.Unicode)]
    static extern int CM_Locate_DevNodeW(out uint node, string id, uint flags);
    [DllImport("cfgmgr32.dll")]
    static extern int CM_Get_DevNode_PropertyW(uint node, ref PropertyKey key, out uint type,
                                              [Out] byte[] data, ref uint length, uint flags);

    internal static string[] PresentIds(string bus) {
        const uint presentEnumerator = 0x101;
        for (int attempt=0; attempt<3; attempt++) {
            uint length;
            if (CM_Get_Device_ID_List_SizeW(out length, bus, presentEnumerator)!=0) break;
            char[] ids = new char[length];
            if (CM_Get_Device_ID_ListW(bus, ids, length, presentEnumerator)==0)
                return new string(ids).ToUpperInvariant().Split(new[]{'\0'},StringSplitOptions.RemoveEmptyEntries);
        }
        throw new InvalidOperationException("无法读取设备列表");
    }

    internal static string BusName(string id) {
        uint node,type,length=1024;
        if(CM_Locate_DevNodeW(out node,id,0)!=0) return "";
        var key=new PropertyKey {guid=new Guid("540b947e-8b40-45bc-a8a2-6a0b894cbda2"),index=4};
        var bytes=new byte[length];
        if(CM_Get_DevNode_PropertyW(node,ref key,out type,bytes,ref length,0)!=0 || type!=18) return "";
        return System.Text.Encoding.Unicode.GetString(bytes,0,(int)length).TrimEnd('\0');
    }

    static int? Level(string id) {
        uint node, type, length=1;
        if (CM_Locate_DevNodeW(out node,id,0)!=0) return null;
        var key = new PropertyKey {guid = new Guid("104EA319-6EE2-4701-BD47-8DDBF425BBE5"),index=2};
        byte[] data = new byte[1];
        if (CM_Get_DevNode_PropertyW(node,ref key,out type,data,ref length,0)==0 &&
            type==3 && length==1 && data[0]<=100) return data[0];
        return null;
    }

    internal sealed class Headset {
        public string Name;
        public string Id;
        public int? Battery;
    }

    internal static List<Headset> Connected() {
        var result = new List<Headset>();
        var search = new Search {size=Marshal.SizeOf(typeof(Search)),connected=1};
        var info = new Device {size=Marshal.SizeOf(typeof(Device))};
        IntPtr iterator = BluetoothFindFirstDevice(ref search,ref info);
        if (iterator==IntPtr.Zero) {
            int error = Marshal.GetLastWin32Error();
            if (error!=259 && error!=1168 && error!=0) throw new System.ComponentModel.Win32Exception(error);
            return result;
        }
        try {
            var ids = PresentIds("BTHENUM");
            do {
                if (info.connected==0) continue;
                string address = info.address.ToString("X12");
                var services = ids.Where(id => id.Contains("&"+address+"_")).ToList();
                if (!services.Any(id => id.StartsWith(@"BTHENUM\{0000111E-") ||
                    id.StartsWith(@"BTHENUM\{0000110B-") || id.StartsWith(@"BTHENUM\{00001108-"))) continue;
                if (result.Any(item=>item.Id==address)) continue;
                int? level = services.OrderByDescending(id=>id.StartsWith(@"BTHENUM\{0000111E-"))
                                     .Select(Level).FirstOrDefault(b=>b.HasValue);
                result.Add(new Headset{Id=address,Name=String.IsNullOrWhiteSpace(info.name)?"蓝牙耳机":info.name,Battery=level});
            } while (BluetoothFindNextDevice(iterator,ref info));
        } finally { BluetoothFindDeviceClose(iterator); }
        return result.OrderByDescending(h=>h.Battery.HasValue).ThenBy(h=>h.Name).ToList();
    }
}
