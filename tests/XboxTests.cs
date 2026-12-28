using System;
class XboxTests {
    static void Check(int? windows,byte type,byte level,int? percent,string band) {
        var sample=Gamepad.Sample.FromXbox(windows,type,level);
        if(sample.Percent!=percent || sample.XboxLevel!=band || sample.VendorXbox)
            throw new Exception("Unexpected XInput reading");
    }
    static void CheckHid() {
        var query = VaderHid.Query();
        if (query.Length != 32 || query[0] != 5 || query[1] != 0xec ||
            Array.FindIndex(query, 2, b => b != 0) >= 0)
            throw new Exception("Wrong HID device info command");

        var report = new byte[32];
        report[0] = 4;
        report[15] = 0xec;
        report[3] = 91;
        int?[] expected = { 0, 25, 50, 75, 100, 100, null };
        for (byte level = 0; level <= 6; level++) {
            report[11] = level;
            var pad = VaderHid.Decode(report, report.Length);
            if (pad == null || pad.Connection != Gamepad.State.Connected || pad.Charging != (level == 6) ||
                pad.Percent != expected[level])
                throw new Exception("Wrong HID level " + level);
        }
        report[11] = 4;
        report[3] = 85;
        if (VaderHid.Decode(report, 32).Percent != 80)
            throw new Exception("Applied model 91 calibration to another controller");
        if (VaderHid.Decode(null, 32) != null || VaderHid.Decode(report, 31) != null ||
            VaderHid.Decode(new byte[15], 32) != null)
            throw new Exception("Short HID report accepted");
        foreach (int i in new[]{0, 11, 15}) {
            byte saved = report[i];
            report[i] = 255;
            if (VaderHid.Decode(report, 32) != null) throw new Exception("Invalid HID data accepted");
            report[i] = saved;
        }
    }

    static void CheckSwitching() {
        const string white = @"USB\VID_045E&PID_028E\X";
        const string blue = @"USB\VID_04B4&PID_2412\D";
        const string other = @"USB\VID_04B4&PID_2412\Other";
        int hidCalls = 0, xboxCalls = 0;
        int? level = 4;
        Func<string[],Gamepad.Sample> read = ids => Gamepad.MeasureDevices(ids,
            id => id == other ? "Flydigi APEX4" : "Flydigi VADER4",
            () => { hidCalls++; return level.HasValue ? Gamepad.Sample.FromHid(91, level) : null; },
            () => { xboxCalls++; return new Gamepad.Sample(Gamepad.State.Connected, 60); });
        if (read(new[]{white}).Percent != 60 || read(new[]{blue}).Percent != 100)
            throw new Exception("Mode routing failed");
        level = null;
        var pending = read(new[]{blue});
        if (pending.Percent != null || pending.Connection != Gamepad.State.Detected ||
            read(new[]{white, blue}).Percent != null || read(new[]{blue, other}).Percent != null ||
            read(new[]{other}).Connection != Gamepad.State.Offline ||
            read(new string[0]).Connection != Gamepad.State.Offline)
            throw new Exception("Unconfirmed connection retained a reading");
        level = 1;
        if (read(new[]{blue}).Percent != 25 || read(new[]{white}).Percent != 60 ||
            hidCalls != 3 || xboxCalls != 2)
            throw new Exception("Reconnect or switch back failed");
    }

    static void Main() {
        CheckHid();
        CheckSwitching();
        if(BitConverter.ToString(VaderXbox.Query())!="A5-10-00-00-00-00-00-00-00-00-00-00-00-00-B5")
            throw new Exception("Wrong GamePadInfo command");
        bool powered;
        var msg=new byte[64];
        msg[46]=0xa5; msg[47]=0x10;
        int[] values={0,6,12,18,25,31,37,43,50,56,62,68,75,81,87,93,100};
        foreach(byte id in new byte[]{85,91,105}) {
            msg[48]=id;
            for(int i=0;i<values.Length;i++) {
                msg[55]=(byte)(98+i);
                if(VaderXbox.Decode(msg,64,out powered)!=values[i])throw new Exception("Wrong battery");
            }
        }
        foreach(int offset in new[]{46,47,48,55}) {
            byte saved=msg[offset]; msg[offset]=0;
            if(VaderXbox.Decode(msg,64,out powered)!=null)throw new Exception("Bad reply accepted");
            msg[offset]=saved;
        }
        if(VaderXbox.Decode(msg,63,out powered)!=null || VaderXbox.Decode(new byte[32],64,out powered)!=null)
            throw new Exception("Short reply accepted");
        msg[55]=255;
        if(VaderXbox.Decode(msg,64,out powered)!=null)throw new Exception("Sentinel accepted");
        msg[48]=91;
        int[] bars = {0, 25, 50, 75, 100, 100};
        for(byte i=1;i<=5;i++) {
            msg[55]=i;
            if(VaderXbox.Decode(msg,64,out powered)!=bars[i])throw new Exception("Wrong model 91 bar count");
        }
        foreach(byte raw in new byte[]{0,6,7,97,115,255}) {
            msg[55]=raw;
            if(VaderXbox.Decode(msg,64,out powered)!=null)throw new Exception("Unknown battery code accepted");
        }
        msg[55]=4;
        foreach(byte id in new byte[]{0,85,105}) {
            msg[48]=id;
            if(VaderXbox.Decode(msg,64,out powered)!=null)throw new Exception("Unexpected bar encoding");
        }
        // Reproduce the cable changes without retaining device-specific IDs.
        msg[48]=91;msg[55]=4;msg[56]=2;msg[58]=1;msg[59]=1;
        foreach(byte flag in new byte[]{1,0,1,2,255}){
            msg[57]=flag;
            if(VaderXbox.Decode(msg,64,out powered)!=100 || powered!=(flag==1))
                throw new Exception("Wrong F4ACC cable state");
        }
        msg[57]=1; msg[55]=6;
        if(VaderXbox.Decode(msg,64,out powered)!=null || powered)throw new Exception("Invalid bars");
        msg[55]=110;
        foreach(byte id in new byte[]{85,91,105}){
            msg[48]=id;
            if(VaderXbox.Decode(msg,64,out powered)!=75 || powered)
                throw new Exception("Unexpected cable flag on a different report format");
        }
        Check(100,1,3,null,null);
        Check(null,255,2,null,null);
        Check(null,0,0,null,null);
        Check(null,2,4,null,null);
        Check(100,2,0,null,"空");
        Check(null,3,1,null,"低");
        Check(null,2,2,null,"中");
        Check(100,3,3,null,"满");
        Check(0,1,0,0,null);
        Check(63,2,2,63,null);
        if(Gamepad.IsVader("Xbox 360 Controller") || !Gamepad.IsVader("Flydigi VADER4"))
            throw new Exception("Unexpected device identity");
        Console.WriteLine("Passed");
    }
}
