using System;
using System.Net;
using System.IO;
using System.Linq;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;

[DataContract]
internal sealed class Place {
    [DataMember(Name="name")] public string Name { get; set; }
    [DataMember(Name="admin1")] public string Region { get; set; }
    [DataMember(Name="admin2")] public string District { get; set; }
    [DataMember(Name="latitude",IsRequired=true)] public double Lat { get; set; }
    [DataMember(Name="longitude",IsRequired=true)] public double Lon { get; set; }
    [DataMember(Name="country_code")] public string Country { get; set; }
    [DataContract] sealed class Results {
        [DataMember(Name="results")] public Place[] Items { get; set; }
    }
    public override string ToString(){return Name+" · "+Region+(District==Region||String.IsNullOrEmpty(District)?"":" "+District);}
    public static Place[] Search(string city){
        string q=city.Trim();
        if(q.Contains(",")||q.Contains("，")){
            string[] fields=q.Split(',','，');
            double lat,lon;
            if(fields.Length!=3||fields[0].Trim()==""||fields[0].Length>20||
               !double.TryParse(fields[1],System.Globalization.NumberStyles.Float,System.Globalization.CultureInfo.InvariantCulture,out lat)||
               !double.TryParse(fields[2],System.Globalization.NumberStyles.Float,System.Globalization.CultureInfo.InvariantCulture,out lon)
               ||!(lat>=-90&&lat<=90&&lon>=-180&&lon<=180))throw new ArgumentException("请填入城市名,纬度,经度。");
            return new[]{new Place{Name=fields[0].Trim(),Lat=lat,Lon=lon,Region="自定义坐标"}};
        }
        if(q.Length<2||q.Length>30)throw new ArgumentException("请输入 2 至 30 个字的城市名。");
        if(q=="宣州"||q=="宣州区")return new[]{new Place{Name="宣州",Region="安徽",District="宣城",Lat=30.94658,Lon=118.7495}};
        if(q.Length>2&&q.EndsWith("市"))q=q.Substring(0,q.Length-1);
        try { return Query(q); }
        catch (WebException) { return Query(q); }
    }

    static Place[] Query(string q) {
        const string searchUrl = "https://geocoding-api.open-meteo.com/v1/search?count=10&language=zh&countryCode=CN&name=";
        return Parse(OpenMeteo.Download(searchUrl + Uri.EscapeDataString(q), 65536));
    }

    internal static Place[] Parse(byte[] bytes) {
        using (var input = new MemoryStream(bytes, false)) {
            var data = (Results)new DataContractJsonSerializer(typeof(Results)).ReadObject(input);
            if (data == null || data.Items == null) return new Place[0];
            return data.Items.Where(p => p != null && p.Country == "CN" &&
                !String.IsNullOrWhiteSpace(p.Name) && p.Name.Length <= 30 &&
                p.Lat >= -90 && p.Lat <= 90 && p.Lon >= -180 && p.Lon <= 180).ToArray();
        }
    }
}
