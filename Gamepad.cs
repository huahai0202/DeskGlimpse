using System;
using System.Linq;
using System.Runtime.InteropServices;

// Use the dedicated battery report when available. Never change input modes.
internal static class Gamepad {
    internal enum State { Checking, Offline, Detected, Connected, Unknown }

    [StructLayout(LayoutKind.Explicit, Size=32)]
    struct Caps {
        [FieldOffset(20)] public ushort vendor;
        [FieldOffset(22)] public ushort product;
    }
    [DllImport("xinput1_4.dll",EntryPoint="#108")]
    static extern uint XInputGetCapabilitiesEx(uint version,uint slot,uint flags,out Caps caps);

    [StructLayout(LayoutKind.Sequential)]
    struct Battery { public byte Type, Level; }
    [DllImport("xinput1_4.dll")]
    static extern uint XInputGetBatteryInformation(uint slot,byte deviceType,out Battery battery);

    internal static bool IsVader(string busName) {
        return busName.IndexOf("Flydigi",StringComparison.OrdinalIgnoreCase)>=0 &&
               busName.Replace(" ","").IndexOf("VADER4",StringComparison.OrdinalIgnoreCase)>=0;
    }
    internal enum PowerState { Normal, Charging, Full }

    internal sealed class Sample {
        static readonly string[] Levels = { "空", "低", "中", "满" };
        // In wired mode the F4ACC reports bars, not charge current.
        // A full reading wins over a stale Windows "charging" flag.
        internal PowerState Power {
            get {
                if (Connection != State.Connected) return PowerState.Normal;
                if (Percent == 100 && (ExternalPower || Charging)) return PowerState.Full;
                if (Charging || (ExternalPower && Percent < 100)) return PowerState.Charging;
                return PowerState.Normal;
            }
        }

        internal readonly State Connection;
        internal readonly int? Percent;
        internal readonly int? Level;
        internal bool VendorXbox,Charging,ExternalPower;
        internal string FilterStatus;
        internal string XboxLevel {
            get { return !Level.HasValue ? null :
                Levels[Level.Value]; }
        }
        internal static Sample FromXbox(int? percent,byte type,byte level) {
            // Only ALKALINE and NIMH have meaningful XInput levels.
            // Reject the common 1000/1000 receiver placeholder even when wired.
            if(percent>=0 && percent<100)return new Sample(State.Connected,percent);
            int? band=(type==2 || type==3) && level<=3 ? (int?)level : null;
            return new Sample(State.Connected,null,band);
        }
        internal Sample(State connection, int? percent=null,int? level=null) {
            Connection = connection;
            if (connection != State.Connected) return;
            if (percent >= 0 && percent <= 100) Percent = percent;
            else if (level >= 0 && level < Levels.Length) Level = level;
        }
    }

    internal static int? PercentOf(int? remaining,int? full) {
        if(!remaining.HasValue || !full.HasValue || full<=0 || remaining<0 || remaining>full) return null;
        return (int)Math.Round(remaining.Value*100.0/full.Value,MidpointRounding.AwayFromZero);
    }

    // Only show what Windows reports. XInput's coarse "full" cannot establish
    // a percentage. Some USB receivers always report 1000/1000 through WGI.
    static int? SystemPercent(out bool charging) {
        charging=false;
        var all=Windows.Gaming.Input.RawGameController.RawGameControllers;
        if(all.Count==0) {
            // The first WinRT enumeration completes asynchronously.
            System.Threading.Thread.Sleep(400);
            all=Windows.Gaming.Input.RawGameController.RawGameControllers;
        }
        var matching=all.Where(p=>p.HardwareVendorId==0x045e && p.HardwareProductId==0x028e).ToArray();
        if(matching.Length!=1) return null;
        var report=matching[0].TryGetBatteryReport();
        if(report==null || report.Status==Windows.System.Power.BatteryStatus.NotPresent) return null;
        charging=report.Status==Windows.System.Power.BatteryStatus.Charging;
        return PercentOf(report.RemainingCapacityInMilliwattHours,report.FullChargeCapacityInMilliwattHours);
    }

    internal static Sample Measure() {
        uint slot;
        var state=Read(out slot);
        if(state==State.Connected) {
            string reason;
            bool externalPower;
            int? vendor=VaderXbox.TryRead(out reason,out externalPower);
            int? percent=null;
            bool charging=false;
            try { percent=SystemPercent(out charging); } catch(Exception) { /* WinRT unavailable */ }
            if(vendor.HasValue)return new Sample(state,vendor) { VendorXbox=true,Charging=charging,ExternalPower=externalPower };
            Battery battery=new Battery();
            try {
                if(XInputGetBatteryInformation(slot,0,out battery)!=0)battery=new Battery();
            } catch(EntryPointNotFoundException) {} catch(DllNotFoundException) {}
            var fallback=Sample.FromXbox(percent,battery.Type,battery.Level);
            fallback.FilterStatus=reason;
            fallback.Charging=charging;
            return fallback;
        }
        return new Sample(state);
    }

    static State Read(out uint slot) {
        slot=4;
        try {
            // 045E:028E is shared with many controllers. Require the physical
            // Flydigi USB node too, so an Xbox emulation device alone cannot match.
            var found=AudioDevices.PresentIds("USB")
                .Where(id=>id.StartsWith(@"USB\VID_045E&PID_028E\"))
                .ToArray();
            if(!found.Any(id=>IsVader(AudioDevices.BusName(id)))) return State.Offline;
            if(found.Length!=1)return State.Detected;
            try {
                for(uint index=0;index<4;index++){
                    Caps c;
                    if(XInputGetCapabilitiesEx(1,index,0,out c)==0 && c.vendor==0x045e && c.product==0x028e) {
                        if(slot!=4)return State.Detected;
                        slot=index;
                    }
                }
                if(slot!=4)return State.Connected;
            } catch(EntryPointNotFoundException) {} catch(DllNotFoundException) {}
            return State.Detected;
        } catch(Exception) { return State.Unknown; }
    }
}
