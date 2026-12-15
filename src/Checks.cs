using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Text.Json;

namespace MW2Control;
internal static class Checks{
    static IEnumerable<DependencyObject> Elements(DependencyObject item){
        yield return item;
        for(int i=0;i<VisualTreeHelper.GetChildrenCount(item);i++)
            foreach(var child in Elements(VisualTreeHelper.GetChild(item,i)))yield return child;
    }
    // Exercise the detached settings view with the synthetic config only.
    static void CheckModePicker(FrameworkElement root,Action<bool,string> check,bool french=false){
        var controls=Elements(root).OfType<Button>().Where(b=>AutomationProperties.GetAutomationId(b).StartsWith("display-")).ToArray();
        string status=french?"Sélectionné":"Selected";
        bool Active(string name)=>controls.Count(b=>AutomationProperties.GetItemStatus(b)==status)==1 &&
            controls.Any(b=>AutomationProperties.GetAutomationId(b)=="display-"+name && AutomationProperties.GetItemStatus(b)==status);
        check(controls.Length==3 && Active("Borderless"),"display picker recognizes saved native mode");
        foreach(string name in new[]{"Windowed","Fullscreen","Borderless"}){
            controls.Single(b=>AutomationProperties.GetAutomationId(b)=="display-"+name).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            check(Active(name),"exclusive display selection "+name);
        }
    }
    public static int Diagnose(){
        var store=new Storage(Storage.Home);
        Directory.CreateDirectory(Storage.Home);
        var report=new List<string>{"MW2 Control 1.4.0  •  read-only display check"};
        try{
            var prefs=store.Load();
            Game.Find(prefs.GamePath);
            report.Add($"Overlay profile: FPS {prefs.Selected.Frames}, network {prefs.Selected.Network}, minimal {prefs.Overlay.Minimal}");
            report.Add($"Overlay layout: background {prefs.Overlay.BackgroundOpacity}%, content {prefs.Overlay.Opacity}%, size {prefs.Overlay.Scale}%, distance {prefs.Overlay.Inset} px");
            if(!Game.Verified(Game.Executable)){report.Add("Unsupported game or location");return 2;}
            report.Add("Verified Steam build 25374019");
            if(File.Exists(Game.ConfigPath)){
                var cfg=new GameOptions(Game.ConfigPath);
                report.Add($"Editable saved options: {cfg.Values.Count}, recognized bindings: {cfg.Bindings.Count}");
                report.Add("Saved display mode: "+cfg.Values.GetValueOrDefault(GameOptions.DisplayKey,"unavailable"));
            }
            var running=Game.Running();
            if(running.Length!=1){report.Add("Open one MW2 Multiplayer instance to verify live variables.");return 3;}
            using var view=new Iw4Display(running[0],true);
            int count=0;
            foreach(var d in Catalogue.All){
                if(Profile.OverlayKey(d.Name))continue;
                var raw=view.Read(d);
                if(raw.HasValue) count++;
                report.Add(d.Name+"  "+(raw.HasValue?d.Format(d.Unpack(raw.Value)):"unavailable"));
            }
            int expected=Catalogue.All.Count(x=>!Profile.OverlayKey(x.Name));
            report.Add($"Verified {count}/{expected} native controls");
            return count==expected?0:4;
        }catch(Exception ex){report.Add(ex.GetType().Name);return 1;}
        finally{File.WriteAllLines(Path.Combine(Storage.Home,"diagnostics.txt"),report);}
    }
    sealed class Fake : IDisplay{
        public bool Alive {get;set;}=true;
        public bool Failed;
        public bool Skip;
        public Dictionary<string,int> V=Catalogue.All.ToDictionary(d=>d.Name,d=>d.Pack(d.Name switch{
            "com_maxfps"=>85,"cg_fov"=>65,Profile.Text=>0,
            "cg_ScoresPing_MaxBars"=>4,"cg_ScoresPing_Interval"=>100,"drawLagometer"=>0,"cg_drawFPS"=>0,
            "safeArea_horizontal" or "safeArea_vertical"=>.85,_=>1}));
        public int? Read(Setting d)=>Skip&&d.Name=="cg_fov"?null:V[d.Name];
        public bool Change(Setting d,int before,int value){
            if(Failed||before!=V[d.Name])return false;
            V[d.Name]=value;return true;
        }
        public void Dispose(){}
    }
    public static int Run(){
        var checks=new List<string>();
        void Check(bool yes,string name){if(!yes)throw new Exception(name);checks.Add("PASS  "+name);}
        try{
            var storage=new Storage(Path.Combine(Environment.CurrentDirectory,"fixtures",Guid.NewGuid().ToString("N")));
            Game.Find();
            ReleaseChecks.Run(storage,Check);
            var prefs=new Preferences{Confirmed=true,Enabled=true};storage.Save(prefs);
            var copy=storage.Load();
            Check(copy.Selected.Values.Count==5&&copy.Selected.Get("com_maxfps")=="240","profile round trip");
            Check(copy.Profiles[2].Get("com_maxfps")=="333"&&copy.Profiles[2].Get("cg_fov")=="80","dedicated 333 preset");
            var fake=new Fake();var initial=new Dictionary<string,int>(fake.V);
            var session=new Session(fake);
            Check(session.Apply(copy.Selected)&&session.Writes==5&&session.Matched==5,"240 / 80 and three visual changes");
            Check(session.Apply(copy.Selected)&&session.Writes==5,"no duplicate writes");
            fake.V["com_maxfps"]=85;
            Check(session.Apply(copy.Selected)&&session.Writes==6,"game reset repaired");
            Check(session.Apply(new Profile())&&initial.All(kv=>fake.V[kv.Key]==kv.Value),"all values restored");
            var ping=new Profile();
            ping.SetPing(2);
            Check(session.Apply(ping)&&fake.V[Profile.Text]==1&&fake.V[Profile.Graph]==0,"numeric scoreboard ping");
            var bad=ping.Copy();bad.Values[Profile.Graph]=1;
            try{bad.Validate();throw new Exception("conflicting ping");}catch(InvalidDataException){}
            Command.Run(ping,"set cg_scoreboardPingGraph 1",false);
            Check(session.Apply(ping)&&fake.V[Profile.Text]==0&&fake.V[Profile.Graph]==1,"switch back to ping bars");
            ping.SetPing(0);
            Check(session.Apply(ping)&&fake.V[Profile.Text]==initial[Profile.Text]&&fake.V[Profile.Graph]==initial[Profile.Graph],"auto releases both ping switches");
            fake.Skip=true;Check(!session.Apply(copy.Selected)&&session.Pending==1,"missing variable reported");
            fake.Skip=false;fake.Failed=true;Check(!session.Apply(copy.Selected),"write failure visible");fake.Failed=false;
            session.Apply(copy.Selected);fake.V["com_maxfps"]=120;session.Apply(new Profile());
            Check(fake.V["com_maxfps"]==120,"external changes preserved");
            int[] ids=[];int opens=0;bool collision=false;
            using var watcher=new Monitor(storage,()=>ids,pid=>{opens++;return fake;},()=>collision);
            watcher.Tick(copy);Check(watcher.State==Phase.Waiting,"idle");
            ids=[101,201];watcher.Tick(copy);Check(watcher.State==Phase.Ambiguous&&opens==0,"multiple games blocked");
            ids=[101];collision=true;watcher.Tick(copy);Check(watcher.State==Phase.Conflict&&opens==0,"second unlocker blocked");
            collision=false;watcher.Tick(copy);Check(watcher.State==Phase.Applied&&opens==1,"attach on launch");
            copy.Enabled=false;watcher.Tick(copy);Check(watcher.State==Phase.Off&&fake.V["com_maxfps"]==120,"pause restores");
            copy.Enabled=true;ids=[201];watcher.Tick(copy);Check(opens==2,"reattach");
            Check(!Game.Verified("other.exe"),"other games rejected");
            var edited=copy.Selected.Copy();Command.Run(edited,"set cg_fov 92",false);
            Check(edited.Get("cg_fov")=="92" && copy.Selected.Get("cg_fov")=="80","typed console command");
            foreach(var command in new[]{"exec script","set cg_fov 300","set r_fog nan","set speed 9","set com_maxfps 250; disconnect","reset all"}){
                try{Command.Run(edited,command,false);throw new Exception("accepted "+command);}catch(InvalidDataException){}
            }
            Check(Catalogue.Reference.Count>=1700,"catalog and rejected commands");
            checks.Add("Game verified here = "+Game.Verified(Game.Executable));
            var app=new Application{ShutdownMode=ShutdownMode.OnExplicitShutdown};
            using(var stream=Application.GetResourceStream(new Uri("pack://application:,,,/Mark.ico"))!.Stream)
            using(var icon=new System.Drawing.Icon(stream,32,32)){
                Check(icon.Width==32,"tray icon available");
            }
            OverlayChecks.Run(Check);
            copy.Selected.SetPing(2);
            copy.Selected.Values["cg_drawFPS"]=1;
            copy.Selected.Values["drawLagometer"]=1;
            watcher.Tick(copy);
            var shell=new Shell(copy,storage,_=>{},()=>{},()=>{}){SampleConfig=ReleaseChecks.Config,DemoFleet=ServerChecks.Run(Check)};
            for(int i=0;i<10;i++){
                shell.PreviewTab(i);shell.State(watcher,false,"Preview");
                var root=(FrameworkElement)shell.Content;
                var size=new Size(1000,705);
                root.Measure(size);root.Arrange(new Rect(size));root.UpdateLayout();
                if(i==5){CheckModePicker(root,Check);root.UpdateLayout();}
                if(i==8)OverlayChecks.Editor(root,Check);
                if(i==9)Check(Elements(root).OfType<Button>().Count(b=>AutomationProperties.GetName(b).StartsWith("Join Mix"))==5,"all five server actions in the English view");
                var image=new RenderTargetBitmap(1000,705,96,96,PixelFormats.Pbgra32);
                image.Render(root);
                var save=new PngBitmapEncoder();save.Frames.Add(BitmapFrame.Create(image));
                using var file=File.Create("view-"+i+".png");save.Save(file);
            }
            Check(true,"ten WPF views rendered");
            var oldConfig=System.Text.Json.JsonSerializer.Deserialize<Preferences>(
                """{"Active":2,"Enabled":true,"Confirmed":true,"Profiles":[{},{},{"Values":{"cg_drawFPS":1,"drawLagometer":1,"com_maxfps":333}},{}]}""")!;
            oldConfig.Validate();
            Check(oldConfig.Selected.Frames&&oldConfig.Selected.Network&&oldConfig.Overlay.Shortcut==8&&oldConfig.Selected.NativeCount==1,
                "upgrade a v1.2 profile with both overlays enabled");
            copy.Theme=1;copy.French=true;
            shell.LoadSettings(copy);
            for(int i=0;i<10;i++){
                shell.PreviewTab(i);shell.State(watcher,false);
                var ui=(FrameworkElement)shell.Content;
                ui.Measure(new Size(880,590));ui.Arrange(new Rect(0,0,880,590));ui.UpdateLayout();
                if(i==5)CheckModePicker(ui,Check,true);
                if(i==8)OverlayChecks.Editor(ui,Check);
                if(i==9)Check(Elements(ui).OfType<Button>().Count(b=>AutomationProperties.GetName(b).StartsWith("Rejoindre Mix"))==5,"all five actions in compact French layout");
            }
            Check(true,"French and light theme");
            return 0;
        }catch(Exception e){checks.Add(e.ToString());return 1;}
        finally{File.WriteAllLines("test-results.txt",checks);}
    }
}
