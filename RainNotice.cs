using System;
using System.Globalization;
using System.IO;
using System.Security;
using Microsoft.Win32;

// The forecast interval identifies a notice even when its probability changes.
// Dismissing the text must not reset either the interval or the cooldown.
internal sealed class RainNotice {
    static readonly TimeSpan Cooldown = TimeSpan.FromHours(2);
    readonly string coordinates;
    string interval = "";
    DateTime issuedUtc;

    internal string Message { get; private set; }

    internal RainNotice(string coordinates) {
        this.coordinates = coordinates;
        Message = "";
    }

    internal bool TryShow(string key, string message, DateTime nowUtc) {
        if (String.IsNullOrEmpty(message) || key == interval) return false;
        if (nowUtc >= issuedUtc && nowUtc - issuedUtc < Cooldown) return false;
        interval = key;
        issuedUtc = nowUtc;
        Message = message;
        return true;
    }

    internal void Dismiss() {
        Message = "";
    }

    // Preserve the four-string registry format used by v3.2.6. REG_MULTI_SZ
    // cannot represent an empty element, so "-" means acknowledged.
    internal string[] ToRecord() {
        if (interval.Length == 0) return null;
        return new[] {
            coordinates, interval, issuedUtc.ToString("O", CultureInfo.InvariantCulture),
            Message.Length == 0 ? "-" : Message
        };
    }

    internal static RainNotice FromRecord(string coordinates, string[] data, DateTime nowUtc) {
        var notice = new RainNotice(coordinates);
        if (data == null || data.Length != 4 || data[0] != coordinates ||
            String.IsNullOrEmpty(data[3]) || data[3].Length > 100) return notice;

        DateTime end, issued;
        if (!DateTime.TryParseExact(data[1], "yyyyMMddHH", CultureInfo.InvariantCulture,
                                    DateTimeStyles.None, out end) ||
            !DateTime.TryParseExact(data[2], "O", CultureInfo.InvariantCulture,
                                    DateTimeStyles.RoundtripKind, out issued) ||
            issued.Kind != DateTimeKind.Utc || issued > nowUtc) return notice;

        notice.interval = data[1];
        notice.issuedUtc = issued;
        notice.Message = data[3] == "-" ? "" : data[3];
        return notice;
    }
}

internal static class RainNoticeStore {
    const string ValueName = "QWeatherRainNotice";

    internal static RainNotice Load(string coordinates) {
        string[] data = null;
        try {
            data = Registry.GetValue(Preferences.RegistryPath, ValueName, null) as string[];
        } catch (IOException) {}
          catch (UnauthorizedAccessException) {}
          catch (SecurityException) {}
        return RainNotice.FromRecord(coordinates, data, DateTime.UtcNow);
    }

    internal static void Save(RainNotice notice) {
        // If storage is unavailable the visible notice still works in memory.
        try {
            var data = notice.ToRecord();
            if (data == null) {
                using (var key = Registry.CurrentUser.OpenSubKey(Preferences.RegistrySubKey, true)) {
                    if (key != null) key.DeleteValue(ValueName, false);
                }
            } else {
                Registry.SetValue(Preferences.RegistryPath, ValueName, data, RegistryValueKind.MultiString);
            }
        } catch (IOException) {}
          catch (UnauthorizedAccessException) {}
          catch (SecurityException) {}
    }
}
