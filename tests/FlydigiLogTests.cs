using System;
using System.IO;
using System.Text;

class FlydigiLogTests {
    static readonly DateTime Now=new DateTime(2026,12,28,16,2,3,DateTimeKind.Local);
    static string Line(int value,int id=85,int age=0) {
        DateTime t=Now.AddSeconds(-age);
        return t.ToString()+":"+t.ToString("yyyy-MM-dd hh:mm:ss fff")+
            " CallBack-- XInput Mode Read gamehandle info(JSON)：{\"0\":{\"DeviceId\":"+id+
            ",\"BatteryPercent\":"+value+"}}\r\n";
    }
    static void Check(string text,int? expected) {
        string file=Path.GetTempFileName();
        try {
            File.WriteAllText(file,text,Encoding.Default);
            DateTime stamp;
            int? result=FlydigiLog.ReadFile(file,Now.ToUniversalTime(),out stamp);
            if(result!=expected)throw new Exception("Unexpected result "+result+" expected "+expected);
        } finally { File.Delete(file); }
    }
    static void Main() {
        for(int i=0;i<=16;i++)Check(Line(i*100/16),i*100/16);
        Check(Line(50,91),50);
        Check(Line(50,105),50);
        Check(Line(50,84),null);
        Check(Line(25,85,301),null);
        Check(Line(25,85,-20),null);
        Check(Line(-1),null);
        Check(Line(101),null);
        Check(Line(25).Replace("XInput","DInput"),null);
        Check(Line(25).Replace("}}","},\"1\":{\"DeviceId\":85,\"BatteryPercent\":50}}"),null);
        Check(Line(25)+Line(75),75);
        Check(Line(50)+"unrelated\r\n"+Line(25).TrimEnd(),50);
        Check(Line(25).Replace("25}}","bad}}"),null);
        Check(new string('x',300000)+"\r\n"+Line(75),75);
        Console.WriteLine("Flydigi log tests passed");
    }
}
