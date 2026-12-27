using System;
class XboxTests {
    static void Check(int? windows,byte type,byte level,int? percent,string band) {
        var sample=Gamepad.Sample.FromXbox(windows,type,level);
        if(sample.Percent!=percent || sample.XboxLevel!=band || sample.Direct || sample.Charging)
            throw new Exception("Unexpected XInput reading");
    }
    static void Main() {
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
