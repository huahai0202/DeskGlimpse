using System;
class XboxTests {
    static void Check(int? windows,byte type,byte level,int? percent,string band) {
        var sample=Gamepad.Sample.FromXbox(windows,type,level);
        if(sample.Percent!=percent || sample.XboxLevel!=band || sample.Direct || sample.Charging)
            throw new Exception("Unexpected XInput reading");
    }
    static void Main() {
        if(BitConverter.ToString(VaderXbox.Query())!="A5-10-00-00-00-00-00-00-00-00-00-00-00-00-B5")
            throw new Exception("Wrong GamePadInfo command");
        var msg=new byte[64];
        msg[46]=0xa5; msg[47]=0x10;
        int[] values={0,6,12,18,25,31,37,43,50,56,62,68,75,81,87,93,100};
        foreach(byte id in new byte[]{85,91,105}) {
            msg[48]=id;
            for(int i=0;i<values.Length;i++) {
                msg[55]=(byte)(98+i);
                if(VaderXbox.Decode(msg,64)!=values[i])throw new Exception("Wrong battery");
            }
        }
        foreach(int offset in new[]{46,47,48,55}) {
            byte saved=msg[offset]; msg[offset]=0;
            if(VaderXbox.Decode(msg,64)!=null)throw new Exception("Bad reply accepted");
            msg[offset]=saved;
        }
        if(VaderXbox.Decode(msg,63)!=null || VaderXbox.Decode(new byte[32],64)!=null)
            throw new Exception("Short reply accepted");
        msg[55]=255;
        if(VaderXbox.Decode(msg,64)!=null)throw new Exception("Sentinel accepted");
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
        if(Gamepad.Sample.FromHid(5).Percent!=100 || !Gamepad.Sample.FromHid(6).Charging)
            throw new Exception("DInput regression");
        Console.WriteLine("Passed");
    }
}
