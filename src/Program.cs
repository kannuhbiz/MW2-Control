using System.Threading;
using System.Windows;
using System.Windows.Threading;
using Forms=System.Windows.Forms;
using System.Runtime.InteropServices;

namespace MW2Control;

internal static class Startup {
    public static string Link=>Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Startup),"MW2 Control.lnk");
    public static bool Enabled=>File.Exists(Link);
    public static void Set(bool on) {
        if(!on&&!Enabled)return;
        string exe=Environment.ProcessPath!;
        dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
        dynamic shortcut=shell.CreateShortcut(Link);
        try{
            if(Enabled && (!String.Equals(Path.GetFileName((string)shortcut.TargetPath),"MW2Control.exe",StringComparison.OrdinalIgnoreCase)
                || (string)shortcut.Arguments!="--watch"))
                throw new IOException("Another shortcut is using this name.");
            if(on){
                shortcut.TargetPath=exe;
                shortcut.Arguments="--watch";
                shortcut.WorkingDirectory=Path.GetDirectoryName(exe);
                shortcut.Description="MW2 Control • MW2 (2009) display profiles";
                shortcut.Save();
            }
        }finally{Marshal.FinalReleaseComObject(shortcut);Marshal.FinalReleaseComObject(shell);}
        if(!on)File.Delete(Link);
    }
}

internal class Program : Application {
    readonly Storage store=new(Storage.Home);
    Preferences prefs=new();
    Monitor monitor=null!;
    OverlayRunner overlay=null!;
    Forms.NotifyIcon icon=null!;
    Shell? shell;
    DispatcherTimer tick=null!;
    bool ending,balloon,configFault;
    const string Unique=@"Local\MW2Control.IW4.2009";
    static string[] args=[];
    string T(string en,string fr)=>prefs.French?fr:en;
    [STAThread] public static int Main(string[] argv){
        args=argv;
        CultureInfo.CurrentCulture=CultureInfo.InvariantCulture;
        if(args.SequenceEqual(["--test"]))return Checks.Run();
        if(args.SequenceEqual(["--diagnose"]))return Checks.Diagnose();
        if(args.SequenceEqual(["--check-overlay"]))return OverlayCheck.Run();
        if(args.SequenceEqual(["--check-servers"]))return ServerChecks.Diagnose();
        using var mutex=new Mutex(true,Unique,out bool first);
        using var signal=new EventWaitHandle(false,EventResetMode.AutoReset,Unique+".show");
        if(!first){if(!args.Contains("--watch"))signal.Set();return 0;}
        try{
            var app=new Program{ShutdownMode=ShutdownMode.OnExplicitShutdown};
            var reg=ThreadPool.RegisterWaitForSingleObject(signal,(_,_)=>app.Dispatcher.BeginInvoke(app.ShowPanel),null,-1,false);
            try{return app.Run();}finally{reg.Unregister(null);}
        }catch(Exception ex){
            new Storage(Storage.Home).Record("Startup error "+ex.GetType().Name+": "+ex.Message);
            if(!args.Contains("--watch"))MessageBox.Show(ex.Message,"MW2 Control");
            return 1;
        }finally{mutex.ReleaseMutex();}
    }

    protected override void OnStartup(StartupEventArgs e) {
        base.OnStartup(e);
        try{prefs=store.Load();}
        catch(Exception){configFault=true;prefs=new Preferences{Enabled=false};store.Record("Settings unreadable. Application is paused.");}
        Game.Find(prefs.GamePath);
        monitor=new Monitor(store);
        overlay=new OverlayRunner(store);
        using var resource=GetResourceStream(new Uri("pack://application:,,,/Mark.ico"))!.Stream;
        icon=new Forms.NotifyIcon{Icon=new System.Drawing.Icon(resource,32,32),Text="MW2 Control",Visible=true};
        icon.MouseClick+=(_,m)=>{if(m.Button==Forms.MouseButtons.Left)ShowPanel();};
        UpdateMenu();
        tick=new DispatcherTimer{Interval=TimeSpan.FromSeconds(2)};
        tick.Tick+=(_,_)=>Refresh();
        tick.Start();
        if(!args.Contains("--watch"))ShowPanel();
        Refresh();
    }
    void UpdateMenu(){
        var old=icon.ContextMenuStrip;
        var menu=new Forms.ContextMenuStrip();
        menu.Items.Add(T("Open MW2 Control","Ouvrir MW2 Control"),null,(_,_)=>ShowPanel());
        menu.Items.Add(T("Launch MW2","Lancer MW2"),null,(_,_)=>LaunchGame());
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add(prefs.Enabled&&prefs.Confirmed?T("Pause and restore","Suspendre et rétablir"):T("Resume","Reprendre"),null,(_,_)=>{
            if(!prefs.Confirmed||configFault){ShowPanel();return;}
            try {
                var next=store.Load();next.Enabled=!prefs.Enabled;
                Accept(next);shell?.LoadSettings(prefs);
            }catch(Exception ex){MessageBox.Show(ex.Message,"MW2 Control");}
        });
        menu.Items.Add(T("Exit and restore","Quitter et rétablir"),null,(_,_)=>Quit());
        icon.ContextMenuStrip=menu;
        if(old!=null)Dispatcher.BeginInvoke(new Action(old.Dispose));
    }
    void Accept(Preferences next) {
        store.Save(next);
        if(prefs.GamePath!=next.GamePath||!File.Exists(Game.Executable)){
            monitor.Release();Game.Find(next.GamePath);
        }
        prefs=next;
        configFault=false;UpdateMenu();Refresh();
    }
    void LaunchGame(){
        try{if(Game.Running().Length==0)Game.Launch();}
        catch(Exception e){MessageBox.Show(e.Message,"Steam");}
    }
    void ShowPanel() {
        if(ending||monitor==null)return;
        if(shell==null){
            shell=new Shell(prefs,store,Accept,LaunchGame,Quit);
            shell.Closing+=(_,e)=>{
                if(ending)return;
                if(!prefs.Tray){e.Cancel=true;Dispatcher.BeginInvoke(Quit);return;}
                e.Cancel=true;shell.Hide();
                if(!balloon && prefs.Notify){
                    icon.ShowBalloonTip(3000,"MW2 Control",T("Still watching for MW2. Open the tray menu to exit.","En attente de MW2. Quittez depuis la zone de notification."), Forms.ToolTipIcon.Info);
                    balloon=true;
                }
            };
        }
        shell.Show();
        if(shell.WindowState==WindowState.Minimized)shell.WindowState=WindowState.Normal;
        shell.Activate();
        shell.State(monitor,configFault,overlay.Status);
    }
    void Refresh(){
        var old=monitor.State;
        monitor.Tick(prefs);
        overlay.Configure(monitor.AttachedPid,prefs);
        var label=Shell.PhaseLabel(monitor.State,prefs.French);
        icon.Text="MW2 Control • "+label;
        tick.Interval=TimeSpan.FromMilliseconds(monitor.State is Phase.Applied or Phase.Loading or Phase.Partial ? 550:2000);
        if(old!=monitor.State && prefs.Notify && shell?.IsVisible!=true && monitor.State is Phase.Applied or Phase.Conflict or Phase.Unsupported or Phase.Partial or Phase.Access)
            icon.ShowBalloonTip(3200,"MW2 Control",label+"   "+monitor.Verification,Forms.ToolTipIcon.Info);
        if(shell?.IsVisible==true)shell.State(monitor,configFault,overlay.Status);
    }
    void Quit(){
        if(ending)return;
        ending=true;tick.Stop();overlay.Dispose();monitor.Dispose();icon.Visible=false;icon.Dispose();Shutdown();
    }
    protected override void OnExit(ExitEventArgs e){
        if(!ending){overlay?.Dispose();monitor?.Dispose();icon?.Dispose();}
        base.OnExit(e);
    }
}
