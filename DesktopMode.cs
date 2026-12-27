using System;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;

// Keep a normal, non-activating window immediately above the desktop icon host.
// Windows handles clipping, so moving an app across the card needs no polling.
internal sealed class DesktopMode : IDisposable {
    delegate void EventProc(IntPtr hook,uint ev,IntPtr hwnd,int obj,int child,uint thread,uint time);
    [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint first,uint last,IntPtr dll,EventProc callback,uint pid,uint thread,uint flags);
    [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr hook);
    [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string name);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd,int command);
    [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hwnd,int index);
    [DllImport("user32.dll")] static extern int SetWindowLong(IntPtr hwnd,int index,int value);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd,IntPtr after,int x,int y,int w,int h,uint flags);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd,out Bounds rect);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(XY pt);
    [StructLayout(LayoutKind.Sequential)] struct Bounds {public int left,top,right,bottom;}
    [StructLayout(LayoutKind.Sequential)] struct XY {public int x,y;}

    readonly Widget window;
    readonly IntPtr handle,hook;
    readonly EventProc callback;
    readonly DispatcherTimer fallback=new DispatcherTimer {Interval=TimeSpan.FromSeconds(1)};
    // Explorer may finish moving the desktop after its foreground event.
    readonly DispatcherTimer settled=new DispatcherTimer {Interval=TimeSpan.FromMilliseconds(180)};
    bool pending,stopped;

    internal DesktopMode(Widget window) {
        this.window=window;
        handle=new WindowInteropHelper(window).EnsureHandle();
        // WS_EX_NOACTIVATE and WS_EX_TOOLWINDOW keep the card out of Alt+Tab.
        SetWindowLong(handle,-20,GetWindowLong(handle,-20)|0x08000080);
        callback=delegate {Schedule();};
        hook=SetWinEventHook(3,3,IntPtr.Zero,callback,0,0,0); // EVENT_SYSTEM_FOREGROUND
        settled.Tick+=delegate {settled.Stop();Sync();};
        fallback.Tick+=delegate {Sync();};
        fallback.Start();
        Schedule();
    }

    void Schedule() {
        if(pending || stopped) return;
        pending=true;
        window.Dispatcher.BeginInvoke(DispatcherPriority.Normal,new Action(delegate {
            pending=false;
            if(stopped) return;
            settled.Stop();
            settled.Start();
            Sync();
        }));
    }

    static IntPtr DesktopHost() {
        IntPtr shell=GetShellWindow();
        if(shell==IntPtr.Zero || FindWindowEx(shell,IntPtr.Zero,"SHELLDLL_DefView",null)!=IntPtr.Zero) return shell;
        // Some Explorer configurations put the icon view on a separate WorkerW.
        IntPtr worker=IntPtr.Zero;
        for(int i=0;i<32;i++) {
            worker=FindWindowEx(IntPtr.Zero,worker,"WorkerW",null);
            if(worker==IntPtr.Zero) break;
            if(IsWindowVisible(worker) && FindWindowEx(worker,IntPtr.Zero,"SHELLDLL_DefView",null)!=IntPtr.Zero)
                return worker;
        }
        return shell;
    }

    void Sync() {
        if(stopped || window.ContextMenu.IsOpen || window.IsMouseCaptured) return;
        var desktop=DesktopHost();
        if(desktop==IntPtr.Zero) return;
        if(IsIconic(handle)) window.WindowState=WindowState.Normal;
        window.PositionWidget();
        if(!window.IsVisible) window.Show();
        // Neither activate the card nor alter another application's position.
        var above=GetWindow(desktop,3); // GW_HWNDPREV
        var owner=GetWindow(handle,4);  // hidden WPF owner when ShowInTaskbar=false
        if(above!=IntPtr.Zero && above==owner) above=GetWindow(above,3);
        if(above!=handle) {
            if(above!=IntPtr.Zero && (GetWindowLong(above,-20)&8)!=0) above=IntPtr.Zero;
            SetWindowPos(handle,above,0,0,0,0,0x13); // NOACTIVATE | NOMOVE | NOSIZE
        }
        window.SetReadingEnabled(Exposed(desktop));
    }

    // Fully transparent pixels let mouse events through to Explorer.
    // Count either the widget or its desktop host as exposed.
    bool VisibleAt(int x,int y,IntPtr desktop) {
        var h=WindowFromPoint(new XY{x=x,y=y});
        return h==handle || h==desktop || GetAncestor(h,2)==desktop;
    }
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,int flags);
    bool Exposed(IntPtr desktop) {
        Bounds b;
        if(!GetWindowRect(handle,out b)) return true;
        int w=b.right-b.left, h=b.bottom-b.top;
        int dx=w/10,dy=h/5;
        return VisibleAt(b.left+w/2,b.top+h/2,desktop) ||
               VisibleAt(b.left+dx,b.top+dy,desktop) ||
               VisibleAt(b.right-dx,b.top+dy,desktop) ||
               VisibleAt(b.left+dx,b.bottom-h/5,desktop) ||
               VisibleAt(b.right-dx,b.bottom-h/5,desktop);
    }

    public void Dispose() {
        stopped=true;
        settled.Stop();
        fallback.Stop();
        if(hook!=IntPtr.Zero) UnhookWinEvent(hook);
        GC.KeepAlive(callback);
    }
}
