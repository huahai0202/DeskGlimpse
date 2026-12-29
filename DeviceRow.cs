using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Shapes;

internal partial class Widget {
    const double DeviceWidth = 216;
    internal readonly DeviceRow audioRow, padRow;

    // The two rows share layout and animation, but their status and colour rules differ.
    internal sealed class DeviceRow : Grid {
        internal readonly Image Icon = new Image();
        internal readonly SmoothText TitleText = Label(15, "#FFFFFF", FontWeights.Bold);
        internal readonly SmoothText Status = Label(12, "#FFFFFF", FontWeights.SemiBold);
        internal readonly SmoothText Number = Label(28, "#FFFFFF", FontWeights.SemiBold);
        internal readonly SmoothText Unit = Label(15, "#FFFFFF", FontWeights.Bold);
        internal readonly Ellipse Dot = new Ellipse { Width = 6, Height = 6 };
        internal readonly Path Bolt = new Path {
            Data = Geometry.Parse("M6,0 L0,7 H3 L2,12 9,5 H5 Z"), Width = 9, Height = 12,
            Fill = Ink("#FFDA54"), Stroke = Ink("#C38624"), StrokeThickness = .45,
            StrokeLineJoin = PenLineJoin.Round, Stretch = Stretch.Fill,
            VerticalAlignment = VerticalAlignment.Center, Visibility = Visibility.Collapsed,
            IsHitTestVisible = false
        };
        internal readonly Border Fill = new Border {
            CornerRadius = new CornerRadius(3), HorizontalAlignment = HorizontalAlignment.Left
        };
        readonly Border track = new Border { CornerRadius = new CornerRadius(3) };
        internal readonly double OfflineOpacity;
        internal bool? Online;
        internal string Accent;

        internal DeviceRow(ImageSource source, double iconHeight, double offlineOpacity) {
            Width = DeviceWidth;
            Height = 60;
            OfflineOpacity = offlineOpacity;
            Icon.Width = 50;
            Icon.Height = iconHeight;
            Icon.Margin = new Thickness(-5, 0, 0, 0);
            Icon.HorizontalAlignment = HorizontalAlignment.Left;
            Icon.VerticalAlignment = VerticalAlignment.Center;
            Icon.Source = source;
            RenderOptions.SetBitmapScalingMode(Icon, BitmapScalingMode.HighQuality);

            // The dot and lightning bolt occupy the same slot. Switching must not shift the text.
            var mark = new Grid {
                Width = 10, Height = 12, Margin = new Thickness(-2, 1, 4, 0),
                VerticalAlignment = VerticalAlignment.Center, IsHitTestVisible = false
            };
            mark.Children.Add(Dot);
            mark.Children.Add(Bolt);
            var sub = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(1, 2, 0, 0) };
            sub.Children.Add(mark);
            sub.Children.Add(Status);
            var text = new StackPanel {
                Margin = new Thickness(53, 0, 0, 0), HorizontalAlignment = HorizontalAlignment.Left,
                VerticalAlignment = VerticalAlignment.Center
            };
            text.Children.Add(TitleText);
            text.Children.Add(sub);

            Unit.Text = "%";
            Unit.Margin = new Thickness(2, 9, 0, 0);
            var reading = new StackPanel {
                Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right,
                VerticalAlignment = VerticalAlignment.Center
            };
            reading.Children.Add(Number);
            reading.Children.Add(Unit);
            var top = new Grid { Height = 40, VerticalAlignment = VerticalAlignment.Top };
            top.Children.Add(Icon);
            top.Children.Add(text);
            top.Children.Add(reading);
            Children.Add(top);
            var meter = new Grid { Height = 5, VerticalAlignment = VerticalAlignment.Bottom };
            meter.Children.Add(track);
            meter.Children.Add(Fill);
            Children.Add(meter);
        }

        internal void ApplyPalette(Brush rail, Brush foreground) {
            track.Background = rail;
            TitleText.Foreground = Unit.Foreground = Status.Foreground = foreground;
            Accent = null;
        }
    }

    void SetConnection(DeviceRow row, bool online, string status, bool charging) {
        row.Status.Text = status;
        Connect(row, online);
        var visible = charging ? Visibility.Visible : Visibility.Collapsed;
        if (row.Bolt.Visibility == visible) return;
        row.Dot.Visibility = charging ? Visibility.Collapsed : Visibility.Visible;
        row.Bolt.Visibility = visible;
        Pulse(row.Bolt);
    }

    string BatteryColor(int? percent) {
        if (!percent.HasValue) return Muted;
        return percent <= 10 ? Critical : percent <= 20 ? Low : NormalStatus;
    }

    void SetReading(DeviceRow row, int? percent, string accent, int? level = null, string band = null) {
        string reading = percent.HasValue ? percent.Value.ToString() : band ?? "—";
        bool changed = row.Number.Text != reading;
        if (changed) {
            row.Number.Text = reading;
            row.Unit.Visibility = percent.HasValue ? Visibility.Visible : Visibility.Collapsed;
            double fraction = level.HasValue ? level.Value / 3.0 : percent.GetValueOrDefault() / 100.0;
            Meter(row.Fill, DeviceWidth * fraction);
        }

        // Replacing an identical brush also invalidates the shared shadow.
        if (row == padRow && (changed || row.Accent == null)) {
            row.Number.Foreground = Ink(LevelColor(level));
        }
        if (row.Accent == accent) return;
        row.Accent = accent;
        string start = percent <= 10 ? "#FF606C" : percent <= 20 ? "#FF9857" : NormalStart;
        row.Fill.Background = Gradient(start, accent, 0);
        if (row == audioRow) {
            row.Dot.Fill = Ink(accent);
            row.Status.Foreground = percent <= 20 ? row.Dot.Fill : Ink(Fore);
            row.Number.Foreground = Ink(percent.HasValue ? Fore : Muted);
        }
    }

    string LevelColor(int? level) {
        return level == 0 ? Critical : level == 1 ? Low : Fore;
    }

    static string PadStatus(Gamepad.State state, Gamepad.PowerState power) {
        switch (state) {
            case Gamepad.State.Checking: return "检测中";
            case Gamepad.State.Detected: return "已识别";
            case Gamepad.State.Offline: return "未连接";
            case Gamepad.State.Connected:
                if (power == Gamepad.PowerState.Full) return "已充满";
                if (power == Gamepad.PowerState.Charging) return "充电中";
                return "已连接";
            default: return "状态未知";
        }
    }

    internal void PresentPad(Gamepad.Sample sample) {
        lastGame = sample;
        var power = sample.Power;
        bool online = sample.Connection == Gamepad.State.Connected;
        var accent = online ? BatteryColor(sample.Percent) :
            sample.Connection == Gamepad.State.Detected ? "#FFD181" : darkInk ? Muted : "#DCE6EF";
        if (padRow.Accent == null || padRow.Online != online ||
            (!online && padRow.Accent != accent)) {
            padRow.Dot.Fill = Ink(online ? NormalStatus : accent);
        }
        SetConnection(padRow, online, PadStatus(sample.Connection, power), power == Gamepad.PowerState.Charging);
        SetReading(padRow, sample.Percent, accent, sample.Level, sample.XboxLevel);
        UpdateTitle();
    }

    internal void Present(AudioDevices.Headset item, string message) {
        lastAudio = item;
        lastMessage = message;
        int? percent = item == null ? null : item.Battery;
        bool charging = item != null && item.Charging;
        audioRow.TitleText.Text = item == null ? "蓝牙耳机" : item.Name;
        audioRow.TitleText.MaxWidth = percent == 100 ? 88 : percent.HasValue ? 102 : 116;
        string status = item == null ? message : charging ? "充电中" :
            !percent.HasValue ? "未上报电量" : percent <= 20 ? "电量低" : "已连接";
        SetConnection(audioRow, item != null, status, charging);
        SetReading(audioRow, percent, BatteryColor(percent));
        string info = item == null ? message :
            item.Name + "  " + (percent.HasValue ? audioRow.Number.Text + "%" : "未上报电量");
        headphoneTitle = "耳机电量 · " + info;
        UpdateTitle();
    }

    void UpdateTitle() {
        var reading = padRow.Number.Text;
        string title = "DeskGlimpse · " + headphoneTitle + "  ·  黑武士4 " + padRow.Status.Text +
            (padRow.Unit.Visibility == Visibility.Visible ? " " + reading + "%" :
                reading == "—" ? "" : " 电量" + reading);
        if (Title != title) Title = title;
    }
}
