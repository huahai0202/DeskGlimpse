using System;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;

internal sealed partial class Settings {
    readonly TextBox apiHost = new TextBox { MaxLength=262, Height=32 };
    readonly PasswordBox apiKey = new PasswordBox { MaxLength=256, Height=32,
        VerticalContentAlignment=VerticalAlignment.Center, Padding=new Thickness(7,0,7,0) };
    string savedHost, savedKey;
    bool forgetKey;
    int credentialsVersion;
    TextBlock lastUpdate;
    internal string WeatherStatus {
        set { if (lastUpdate != null) lastUpdate.Text = value; }
    }

    void Configure(Preferences target) {
        string host = QWeather.NormalizeHost(apiHost.Text);
        string key = apiKey.Password.Trim();
        if (host == "" && key == "" && (forgetKey || String.IsNullOrEmpty(savedKey))) {
            target.ApiHost = target.ProtectedKey = null;
            return;
        }
        if (!QWeather.ValidHost(host)) throw new ArgumentException("请填写控制台设置中的 API Host。");
        if (key == "" && (forgetKey || host != savedHost || String.IsNullOrEmpty(savedKey)))
            throw new ArgumentException("请填写与 API Host 对应的 API Key。");
        target.ProtectedKey = key.Length > 0 ? QWeather.Protect(host,key) : savedKey;
        target.ApiHost = host;
    }

    void Credentials() {
        Section("和风天气","\uE72E");
        savedHost = p.ApiHost; savedKey = p.ProtectedKey;
        apiHost.Text = savedHost ?? "";
        apiHost.ToolTip = "控制台 → 设置 → API Host";
        apiKey.ToolTip = "控制台 → 项目管理 → 添加凭据 → API KEY";
        apiKey.BorderBrush = Ink("#35FFFFFF");
        apiKey.BorderThickness = new Thickness(0);
        foreach (var field in new Control[]{apiHost,apiKey}) {
            var caption = Txt(field == apiHost ? "API Host" : "API Key");
            caption.Width = 86;
            var line = new DockPanel {Margin=new Thickness(0,3,0,3)};
            AutomationProperties.SetName(field,caption.Text);
            line.Children.Add(caption);
            if (field == apiKey) {
                var box=new Border{CornerRadius=new CornerRadius(8),BorderBrush=Ink("#35FFFFFF"),
                    BorderThickness=new Thickness(1),Child=apiKey,Height=32};
                apiKey.Foreground=Brushes.White;
                apiKey.CaretBrush=Brushes.White;
                apiKey.Background=Brushes.Transparent;
                box.Background=Ink("#30000000");
                apiKey.Height=28;
                apiKey.Margin=new Thickness(4,0,4,0);
                apiKey.GotKeyboardFocus+=delegate{box.BorderBrush=Ink(Primary);};
                apiKey.LostKeyboardFocus+=delegate{box.BorderBrush=Ink("#35FFFFFF");};
                line.Children.Add(box);
            } else line.Children.Add(field);
            group.Children.Add(line);
        }
        var guide = Note(p.Configured ? "密钥已加密保存，留空沿用。更换 Host 时请重新输入。" :
            "在和风控制台的「设置」复制 Host，在「项目管理」创建密钥。");
        Note("完整功能需启用天气预报、分钟降水、天气预警和 GeoAPI。");
        var verify = ButtonFor("测试连接");
        var clear = ButtonFor("清除凭据");
        clear.Margin = new Thickness(8,0,0,0);
        var buttons = Inline();
        buttons.Children.Add(verify);buttons.Children.Add(clear);
        lastUpdate = Txt(p.Configured ? "等待更新" : "尚未配置",12,Muted);
        lastUpdate.Margin = new Thickness(0,0,6,0);
        var lineStatus = Pair(lastUpdate,buttons);
        lineStatus.Margin = new Thickness(0,5,0,2);
        group.Children.Add(lineStatus);
        var status = Note("");
        status.Visibility=Visibility.Collapsed;
        Action changed = delegate {
            credentialsVersion++;
            status.Visibility=Visibility.Collapsed;
            error.Text="";
        };
        apiHost.TextChanged += delegate { changed(); };
        apiKey.PasswordChanged += delegate { changed(); };
        clear.Click += delegate {
            forgetKey=true;apiHost.Clear();apiKey.Clear();
            guide.Text="保存后移除本机凭据，取消可保留。";
        };
        verify.Click += async delegate {
            int edit = credentialsVersion;
            verify.IsEnabled=false;verify.Content="测试中";
            status.Visibility=Visibility.Visible;
            status.Text="正在请求当前地点的天气实况…";status.Foreground=Ink(Muted);
            try {
                var draft=p.Copy();Configure(draft);
                var sample=await Task.Run(()=>XuanchengWeather.Test(draft));
                if(edit!=credentialsVersion || finished)return;
                status.Text="连接成功    "+draft.City+" · "+sample.Description+"  "+sample.Degrees+"°C    "+
                    sample.Observed.ToOffset(TimeSpan.FromHours(8)).ToString("HH:mm")+" 实况";
                if(!String.IsNullOrEmpty(sample.Attribution))status.Text+="\n"+sample.Attribution;
                status.Foreground=Ink("#B4DAFF");
            } catch(Exception ex) {
                if(edit!=credentialsVersion || finished)return;
                status.Text=ex is ArgumentException || ex is WeatherError ? ex.Message : "未能取得实况，请检查网络或稍后重试。";
                status.Foreground=Ink("#FFB5AC");
            } finally {verify.Content="测试连接";verify.IsEnabled=true;}
        };
        // Never transmit incomplete credentials during a live layout preview.
        edits.Add(delegate {
            if(collectingPreview)return;
            try { Configure(p); }
            catch(ArgumentException ex) { Fail(!QWeather.ValidHost(QWeather.NormalizeHost(apiHost.Text)) ?
                (FrameworkElement)apiHost : apiKey,2,ex.Message); }
        });
    }
}
