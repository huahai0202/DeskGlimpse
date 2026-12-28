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
    // The F4ACC returned 4 with its full-charge LED lit in both modes.
    // Interpolate lower steps as estimates. Other models keep their original scale.
    internal static int BarPercent(int model, int level) {
        int full = model == 91 ? 4 : 5;
        return Math.Min(level, full) * 100 / full;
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
        internal static Sample FromHid(int model, int? level) {
            // A visible USB receiver alone does not establish a live connection.
            if (!level.HasValue || level < 0 || level > 6) return new Sample(State.Detected);
            if (level == 6) return new Sample(State.Connected) { Charging = true };
            return new Sample(State.Connected, BarPercent(model, level.Value));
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
        return MeasureDevices(AudioDevices.PresentIds("USB"), AudioDevices.BusName,
                              VaderHid.TryRead, MeasureXbox);
    }

    // Re-evaluate the physical USB nodes on every poll. Never reuse a previous
    // mode's reading while Windows replaces one set of interfaces with another.
    internal static Sample MeasureDevices(string[] ids, Func<string,string> busName,
                                          Func<Sample> readHid, Func<Sample> readXbox) {
        var hid = ids.Where(id => id.StartsWith(@"USB\VID_04B4&PID_2412\", StringComparison.OrdinalIgnoreCase)).ToArray();
        var xbox = ids.Where(id => id.StartsWith(@"USB\VID_045E&PID_028E\", StringComparison.OrdinalIgnoreCase)).ToArray();
        bool blue = hid.Any(id => IsVader(busName(id)));
        bool white = xbox.Any(id => IsVader(busName(id)));
        if (!blue && !white) return new Sample(State.Offline);
        if (blue && white) return new Sample(State.Detected);
        if (blue) return (hid.Length == 1 ? readHid() : null) ?? new Sample(State.Detected);
        return xbox.Length == 1 ? readXbox() : new Sample(State.Detected);
    }

    static Sample MeasureXbox() {
        uint slot;
        var state = ReadXboxSlot(out slot);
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

    static State ReadXboxSlot(out uint slot) {
        slot = 4;
        try {
            for (uint index = 0; index < 4; index++) {
                Caps c;
                if (XInputGetCapabilitiesEx(1, index, 0, out c) == 0 &&
                    c.vendor == 0x045e && c.product == 0x028e) {
                    if (slot != 4) return State.Detected;
                    slot = index;
                }
            }
            if (slot != 4) return State.Connected;
        } catch (EntryPointNotFoundException) {} catch (DllNotFoundException) {}
        return State.Detected;
    }
}
