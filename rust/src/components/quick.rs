//! Component-specific controls used by the shared inspector.
pub fn switches(id: &str) -> &'static [(&'static str, &'static str)] {
    match id {
        "mic" => &[("MicTap", "单击切换静音")],
        "work" => &[("WeekdaysOnly", "周末显示休息")],
        "focus" => &[
            ("FocusSound", "阶段结束提示音"),
            ("FocusAuto", "自动开始下一阶段"),
            ("FocusLong", "每 4 轮长休息（休息时长 × 3）"),
        ],
        "sit" => &[("SitSound", "提醒时播放声音")],
        "days" => &[
            ("ShowEventDate", "显示目标日期"),
            ("AnnualEvent", "所有倒数日每年重复"),
        ],
        "Clock" => &[
            ("Clock12", "12 小时制"),
            ("ClockSeconds", "显示秒数"),
            ("ClockNumeric", "数字日期"),
        ],
        "Weather" => &[
            ("Daily", "今日高低温"),
            ("RainChart", "未来 2 小时降水趋势"),
            ("Warnings", "气象预警"),
            ("Alerts", "未来 3 小时降雨提醒"),
            ("Cooling", "明日降温提醒"),
        ],
        "RecentMemos" => &[
            ("MemoDone", "显示已完成"),
            ("MemoPast", "显示过去日期"),
            ("MemoOldest", "按日期从早到晚"),
        ],
        "net" => &[
            ("NetGraph", "显示网速曲线"),
            ("NetBits", "使用 Mbps"),
            ("NetWifi", "显示 Wi-Fi 入口"),
        ],
        "perf" => &[
            ("PerfCpu", "CPU 使用率"),
            ("PerfGpu", "GPU 使用率"),
            ("PerfMemory", "内存占用"),
        ],
        "spectrum" => &[
            ("SpectrumMirror", "居中对称"),
            ("SpectrumTitle", "显示标题"),
        ],
        "uptime" => &[("UptimeCompact", "紧凑时间格式")],
        "temp" => &[("TempF", "使用华氏温度")],
        "year" => &[
            ("YearDetail", "显示今日与本月进度"),
            ("YearBar", "显示进度条"),
        ],
        "codex" => &[("CodexPrivate", "隐藏账号名称")],
        "capture" => &[("RecordFirst", "录屏按钮放在左侧")],
        "hotspot" => &[("HotspotShortcut", "显示系统设置按钮")],
        "holiday" => &[("ShowRestDate", "显示标休日期")],
        "Media" => &[("OnlineLyrics", "在线歌词")],
        _ => &[],
    }
}
pub fn link(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "Clock" | "RecentMemos" => ("calendar", "打开月历"),
        "holiday" => ("open_rest", "月历标休"),
        "net" => ("system:wifi", "选择 Wi-Fi 网络"),
        "hotspot" => ("system:hotspot", "热点名称、密码与频段"),
        "volume" | "mic" | "spectrum" => ("system:sound", "系统声音与设备"),
        "power" => ("power_settings","打开 Windows 电源和电池设置"),
        "brightness" => ("system:display", "系统显示设置"),
        "clipboard" => ("system:clipboard", "系统剪贴板设置"),
        "Audio" | "Pad" => ("system:bluetooth", "蓝牙与设备"),
        _ => return None,
    })
}
pub fn number(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match id {
        "RecentMemos" => ("MemoRows", "最多显示", "条"),
        "clipboard" => ("ClipRows", "每页条数", "条"),
        "Audio" => ("HeadSeconds", "刷新间隔", "秒"),
        "Pad" => ("PadSeconds", "刷新间隔", "秒"),
        "brightness" => ("LightStep", "调节步长", "%"),
        "volume" => ("VolumeStep", "调节步长", "%"),
        "timer" => ("TimerMinutes", "默认倒计时", "分"),
        "ping" => ("PingSeconds", "检测间隔", "秒"),
        _ => return None,
    })
}

pub fn presets(id: &str) -> &'static [(&'static str, &'static str)] {
    match id {
        "work" => &[
            ("早班", "08:00-17:00"),
            ("常规", "09:00-18:00"),
            ("夜班", "22:00-06:00"),
        ],
        "focus" => &[("15 / 3", "15/3"), ("25 / 5", "25/5"), ("50 / 10", "50/10")],
        "sit" => &[("30 分钟", "30"), ("45 分钟", "45"), ("60 分钟", "60")],
        _ => &[],
    }
}
