using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;

namespace MW2Control;

internal sealed class OverlayWindow : Window {
    const int HotId=0x4D32;
    const int NoActivate=0x08000000,Transparent=0x20,ToolWindow=0x80;
    const uint PositionOnly=0x0010|0x0004;
    [StructLayout(LayoutKind.Sequential)] internal struct Box { public int X,Y,Right,Bottom; }
    [StructLayout(LayoutKind.Sequential)] struct Origin {public int X,Y;}
    [DllImport("user32")] static extern nint GetForegroundWindow();
    [DllImport("user32")] static extern bool GetClientRect(nint h,out Box b);
    [DllImport("user32")] static extern bool ClientToScreen(nint h,ref Origin p);
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(nint h,out int pid);
    [DllImport("user32")] static extern bool IsIconic(nint h);
    [DllImport("user32")] static extern bool IsWindowVisible(nint h);
    [DllImport("user32")] static extern int GetWindowLongW(nint h,int key);
    [DllImport("user32")] static extern int SetWindowLongW(nint h,int key,int v);
    [DllImport("user32")] static extern bool SetWindowPos(nint h,nint after,int x,int y,int width,int height,uint flags);
    [DllImport("user32")] static extern bool RegisterHotKey(nint h,int id,uint mods,uint key);
    [DllImport("user32")] static extern bool UnregisterHotKey(nint h,int id);
    readonly OverlaySurface surface=new();
    readonly nint hwnd;
    readonly HwndSource source;
    int registered=-1;
    public bool HiddenByUser {get;private set;}
    public bool KeyError {get;private set;}
    public bool NonInteractive=>
        (GetWindowLongW(hwnd,-20)&(Transparent|NoActivate|ToolWindow))==(Transparent|NoActivate|ToolWindow);
    public OverlayWindow(){
        Title="MW2 Control • Overlay";
        WindowStyle=WindowStyle.None;AllowsTransparency=true;Background=Brushes.Transparent;
        ShowActivated=false;Focusable=false;IsHitTestVisible=false;ShowInTaskbar=false;
        ResizeMode=ResizeMode.NoResize;SizeToContent=SizeToContent.WidthAndHeight;
        Topmost=true;WindowStartupLocation=WindowStartupLocation.Manual;
        Content=surface;
        hwnd=new WindowInteropHelper(this).EnsureHandle();
        source=HwndSource.FromHwnd(hwnd)!;
        SetWindowLongW(hwnd,-20,GetWindowLongW(hwnd,-20)|Transparent|NoActivate|ToolWindow);
        source.AddHook(Message);
    }
    nint Message(nint window,int msg,nint w,nint l,ref bool handled){
        if(msg==0x312&&w==HotId){
            HiddenByUser=!HiddenByUser;
            if(HiddenByUser)Hide();
            handled=true;
        }
        if(msg==0x84){handled=true;return -1;}
        if(msg==0x21){handled=true;return 3;}
        return 0;
    }
    public void Shortcut(int key,bool background=false){
        if(registered==key){
            if(key==0&&!background)HiddenByUser=false;
            return;
        }
        if(registered>0&&!KeyError)UnregisterHotKey(hwnd,HotId);
        registered=key;
        KeyError=key!=0&&!RegisterHotKey(hwnd,HotId,0x4006,(uint)(0x6f+key));
        if(!background && (key==0||KeyError))HiddenByUser=false;
    }
    protected override void OnClosed(EventArgs e){
        Shortcut(0);source.RemoveHook(Message);base.OnClosed(e);
    }
    public static bool GameArea(int pid,out Box b){
        nint g=GetForegroundWindow();
        b=default;
        if(g==0||IsIconic(g)||!IsWindowVisible(g)||GetWindowThreadProcessId(g,out int actual)==0||
           actual!=pid||!GetClientRect(g,out var r)||r.Right<320||r.Bottom<200)return false;
        Origin p=new();
        if(!ClientToScreen(g,ref p))return false;
        b=new(){X=p.X,Y=p.Y,Right=p.X+r.Right,Bottom=p.Y+r.Bottom};return true;
    }
    internal static (int X,int Y) Position(Box b,int width,int height,int corner,int pad){
        int x=corner%2==0?b.X+pad:b.Right-width-pad;
        int y=corner<2?b.Y+pad:b.Bottom-height-pad;
        return (Math.Clamp(x,b.X,Math.Max(b.X,b.Right-width)),Math.Clamp(y,b.Y,Math.Max(b.Y,b.Bottom-height)));
    }
    public bool Draw(Box rect,OverlayOptions settings,Snapshot data,bool fps,bool net){
        if(!NonInteractive||HiddenByUser){Hide();return false;}
        surface.Present(data,settings,fps,net);
        var dpi=VisualTreeHelper.GetDpi(this).DpiScaleX;
        double scale=Math.Min(settings.Scale/100d,Math.Min((rect.Right-rect.X)/(surface.Width*dpi),(rect.Bottom-rect.Y)/(surface.Height*dpi)));
        if(surface.LayoutTransform is not ScaleTransform st || st.ScaleX!=scale)
            surface.LayoutTransform=new ScaleTransform(scale,scale);
        var (x,y)=Position(rect,(int)Math.Ceiling(surface.Width*scale*dpi),(int)Math.Ceiling(surface.Height*scale*dpi),
            settings.Corner,(int)Math.Round(settings.Inset*dpi));
        if(!SetWindowPos(hwnd,0,x,y,0,0,PositionOnly|1)){Hide();return false;}
        if(!IsVisible)Show();
        if(!NonInteractive){Hide();return false;}
        return IsWindowVisible(hwnd);
    }
}

internal sealed class OverlayRunner : IDisposable {
    readonly Storage store;
    readonly DispatcherTimer timer=new(){Interval=TimeSpan.FromMilliseconds(100)};
    OverlayWindow? window;
    Iw4Display? game;
    Presents? trace;
    Metrics metrics=new();
    int current;
    long lastDraw,backgroundAt;
    bool fps,net;
    OverlayOptions options=new();
    Snapshot? last;
    string state="Off";
    public string Status=>state;
    public OverlayRunner(Storage s){store=s;timer.Tick+=(_,_)=>Refresh();}
    public void Configure(int id,Preferences p){
        var cfg=p.Overlay;
        bool frames=p.Selected.Frames;
        bool network=p.Selected.Network&&!(cfg.Minimal&&frames);
        if(id==0||(!network&&!frames)||!p.Confirmed||!p.Enabled){if(game!=null)Dispose();return;}
        if(current==id && frames==fps && network==net){
            if(!ReferenceEquals(options,cfg)){options=cfg;window?.Shortcut(0);}
            return;
        }
        Dispose();
        try{
            current=id;fps=frames;net=network;options=cfg;
            game=new Iw4Display(id,true);
            window=new OverlayWindow();
            if(!window.NonInteractive)throw new InvalidOperationException();
            timer.Start();Refresh();
        }catch(Exception e){Dispose();Set("Unavailable • "+e.GetType().Name);}
    }
    void Set(string value){
        if(value==state)return;
        state=value;store.Record("Overlay • "+value);
    }
    void Refresh(){
        if(game==null||window==null)return;
        try{
            long now=Environment.TickCount64;
            if(!game.Alive){Dispose();return;}
            if(!OverlayWindow.GameArea(current,out var rect)){
                if(window.IsVisible)window.Hide();
                window.Shortcut(0,true);
                if(backgroundAt==0)backgroundAt=now;
                if(now-backgroundAt>2500 && (trace!=null||last!=null)){
                    trace?.Dispose();trace=null;metrics=new();last=null;
                }
                Set("Waiting for foreground");return;
            }
            backgroundAt=0;
            window.Shortcut(options.Shortcut);
            if(window.HiddenByUser){
                if(last!=null){trace?.Dispose();trace=null;metrics=new();last=null;}
                Set("Hidden");return;
            }
            if(fps)trace??=new Presents(current);
            if(last==null||now-lastDraw>=190){
                lastDraw=now;
                last=metrics.Sample(now,trace?.Drain()??[],fps?game.EngineFrames():null,net?game.Network():null,trace?.Status??"Off");
                string text=(fps?last.Frames:"")+(net?" "+last.Network:"");
                bool drawn=window.Draw(rect,options,last,fps,net);
                Set((drawn?"Visible • "+text.Trim():"Waiting for display")+(window.KeyError?" • Shortcut busy":""));
            }
        }catch(Exception e){Dispose();Set("Unavailable • "+e.GetType().Name);}
    }
    public void Dispose(){
        timer.Stop();window?.Close();window=null;trace?.Dispose();trace=null;
        game?.Dispose();game=null;metrics=new();current=0;last=null;lastDraw=backgroundAt=0;Set("Off");
    }
}
