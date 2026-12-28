using System;
using System.IO;
using System.Text;

// Pure state and parser checks. No hardware, network, clock or registry dependencies.
internal static class StateTests {
    static void Check(bool ok, string name) {
        if (!ok) throw new Exception(name);
    }

    static void RainPersistence() {
        var now = new DateTime(2026, 12, 28, 16, 0, 0, DateTimeKind.Utc);
        const string area = "30.94658,118.74950";
        var notice = new RainNotice(area);
        Check(notice.ToRecord() == null, "Empty store");
        Check(notice.TryShow("2026122901", "80%", now), "First alert");
        var saved = notice.ToRecord();
        var restored = RainNotice.FromRecord(area, saved, now);
        Check(restored.Message == "80%", "Restore pending notice");
        restored.Dismiss();
        var closed = RainNotice.FromRecord(area, restored.ToRecord(), now);
        Check(closed.Message == "", "Restore dismissal");
        Check(!closed.TryShow("2026122901", "90%", now.AddHours(3)), "Same interval");
        Check(!closed.TryShow("2026122902", "90%", now.AddMinutes(119)), "Cooldown");
        Check(closed.TryShow("2026122903", "90%", now.AddHours(2)), "Cooldown boundary");
        Check(RainNotice.FromRecord("other", saved, now).Message == "", "Other city");
        Check(RainNotice.FromRecord(area, saved, now.AddMinutes(-1)).Message == "", "Future timestamp");
        Check(RainNotice.FromRecord(area, null, now).Message == "", "Missing value");
        saved[1] = "2026132901";
        Check(RainNotice.FromRecord(area, saved, now).Message == "", "Malformed interval");
    }

    static void ControllerPower() {
        var pad = new Gamepad.Sample(Gamepad.State.Connected, 80) { ExternalPower = true };
        Check(pad.Power == Gamepad.PowerState.Charging, "Wired, partial");
        pad.ExternalPower = false;
        Check(pad.Power == Gamepad.PowerState.Normal, "Unplug");
        pad = new Gamepad.Sample(Gamepad.State.Connected, 100) { ExternalPower = true, Charging = true };
        Check(pad.Power == Gamepad.PowerState.Full, "Wired, full");
        pad = Gamepad.Sample.FromXbox(100, 1, 3);
        Check(!pad.Percent.HasValue && pad.Power == Gamepad.PowerState.Normal, "Receiver placeholder");
        pad = new Gamepad.Sample(Gamepad.State.Offline, 100, 1) { ExternalPower = true, Charging = true };
        Check(pad.Power == Gamepad.PowerState.Normal && pad.XboxLevel == null && pad.Percent == null, "Offline");
        pad = new Gamepad.Sample(Gamepad.State.Connected, 101, 4);
        Check(pad.XboxLevel == null && pad.Percent == null, "Invalid device reading");
    }

    static void WeatherInput() {
        using (var input = new MemoryStream(new byte[8192]))
            Check(OpenMeteo.ReadLimited(input, 8192).Length == 8192, "Exact byte limit");
        try {
            using (var input = new MemoryStream(new byte[8193]))
                OpenMeteo.ReadLimited(input, 8192);
            throw new Exception("Excess bytes accepted");
        } catch (InvalidDataException) {}
        var data = Encoding.UTF8.GetBytes(@"{""results"":[null,
            {""name"":""A"",""country_code"":""CN"",""latitude"":91,""longitude"":42},
            {""name"":""B"",""country_code"":""CN"",""latitude"":39,""longitude"":116}]}");
        var places = Place.Parse(data);
        Check(places.Length == 1 && places[0].Name == "B", "Filter invalid geocoding results");
    }

    static void PreferenceRanges() {
        var p = new Preferences();
        p.Scale = Preferences.ScaleRange.Min;
        p.Threshold = Preferences.ThresholdRange.Max;
        p.Validate();
        p.PadSeconds = Preferences.PadSecondsRange.Min - 1;
        try {
            p.Validate();
            throw new Exception("Invalid device refresh interval accepted");
        } catch (ArgumentException) {}
        Check(!Preferences.ValidFont("C:/font") && Preferences.ValidFont("Segoe UI"), "Font filter");
    }

    static int Main() {
        try {
            RainPersistence();
            ControllerPower();
            WeatherInput();
            PreferenceRanges();
            Console.WriteLine("Rain persistence, controller power weather input and settings passed");
            return 0;
        } catch (Exception e) {
            Console.Error.WriteLine(e);
            return 1;
        }
    }
}
