using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Controls.Primitives;
using System.Windows.Automation;
using System.Text.Json;
using Microsoft.Win32;
using System.Windows.Threading;
using Brush=System.Windows.Media.Brush;

namespace MW2Control;
internal sealed partial class Shell : Window {
    readonly Storage store;
    readonly Action<Preferences> save;
    readonly Action play,quit;
    Preferences draft=new();
    bool dirty,light;
    int tab;
    TextBlock status=null!,footer=null!,info=null!,led=null!;
    readonly Dictionary<string,TextBlock> live=new();
    readonly List<string> history=new();
    string T(string en,string fr)=>draft.French?fr:en;
    static Brush Hex(string h){var b=(SolidColorBrush)new BrushConverter().ConvertFromString("#"+h)!;b.Freeze();return b;}
    Brush bg=>Hex(light?"EFF2F5":"101419");
    Brush rail=>Hex(light?"F9FAFC":"14191F");
    Brush panel=>Hex(light?"FFFFFF":"1A2129");
    Brush line=>Hex(light?"D1D8DF":"2D3842");
    Brush flat=>Hex(light?"E5EBF0":"242D36");
    Brush ink=>Hex(light?"18222A":"F0F4F7");
    Brush mute=>Hex(light?"526271":"A4B2BF");
    Brush gold=>Hex(light?"985600":"FFBE55");
    Brush accent=>Hex("FFBF55");
    static Thickness M(double x=0,double y=0,double r=0,double b=0)=>new(x,y,r,b);
    static StackPanel Stack(bool horizontal=false)=>new(){Orientation=horizontal?Orientation.Horizontal:Orientation.Vertical};
    static StackPanel Join(bool row,params UIElement[] list){var s=Stack(row);foreach(var item in list)s.Children.Add(item);return s;}
    static Grid Split(double fraction,UIElement left,UIElement right,int gap=0){
        var g=new Grid();
        g.ColumnDefinitions.Add(new(){Width=fraction<0?GridLength.Auto:new(fraction,GridUnitType.Star)});
        g.ColumnDefinitions.Add(new(){Width=new(gap)});
        g.ColumnDefinitions.Add(new(){Width=fraction>=1?GridLength.Auto:new(fraction<0?1:1-fraction,GridUnitType.Star)});
        g.Children.Add(left);Grid.SetColumn(right,2);g.Children.Add(right);return g;
    }
    Border Box(UIElement el,Brush fill,int pad=16,int radius=10)=>new(){
        Background=fill,Padding=new(pad),CornerRadius=new(radius),BorderBrush=line,BorderThickness=new(1),Child=el};
    TextBlock Txt(string s,double size=14,Brush? color=null,bool strong=false,Thickness margin=default)=>new(){
        Text=s,FontSize=size,FontWeight=strong?FontWeights.SemiBold:FontWeights.Normal,Foreground=color??ink,
        TextWrapping=TextWrapping.Wrap,Margin=margin,VerticalAlignment=VerticalAlignment.Center};
    Button Btn(string s,Action click,bool main=false,bool sel=false){
        var b=new Button{Content=s,FontWeight=FontWeights.SemiBold,FontSize=13,Foreground=main?Hex("1B1913"):sel?gold:ink,
            Padding=new(14,9,14,9),MinHeight=36,Background=main?accent:sel?Hex(light?"FEECCB":"393025"):flat,Cursor=Cursors.Hand,
            HorizontalContentAlignment=HorizontalAlignment.Center};
        var template=new ControlTemplate(typeof(Button));
        var border=new FrameworkElementFactory(typeof(Border));
        border.SetValue(Border.CornerRadiusProperty,new CornerRadius(6));
        border.SetValue(Border.BackgroundProperty,new TemplateBindingExtension(Control.BackgroundProperty));
        border.SetValue(Border.PaddingProperty,new TemplateBindingExtension(Control.PaddingProperty));
        var presenter=new FrameworkElementFactory(typeof(ContentPresenter));
        presenter.SetValue(VerticalAlignmentProperty,VerticalAlignment.Center);
        presenter.SetValue(HorizontalAlignmentProperty,new TemplateBindingExtension(Control.HorizontalContentAlignmentProperty));
        border.AppendChild(presenter);template.VisualTree=border;b.Template=template;
        b.MouseEnter+=(_,_)=>b.Opacity=.77;b.MouseLeave+=(_,_)=>b.Opacity=1;
        b.Click+=(_,_)=>Guard(click);
        return b;
    }
    TextBox Field(string value=""){
        var t=new TextBox{Text=value,Background=bg,Foreground=ink,BorderBrush=line,CaretBrush=ink,
            FontSize=14,Padding=new(10,6,10,6),MinHeight=34,VerticalContentAlignment=VerticalAlignment.Center};
        t.GotKeyboardFocus+=(_,_)=>t.SelectAll();return t;
    }
    void Guard(Action a){
        try{a();}
        catch(Exception ex){MessageBox.Show(this,ex.Message,Title,MessageBoxButton.OK,MessageBoxImage.Warning);}
    }
    void Changed(){dirty=true;footer.Text=T("Unsaved changes","Modifications non enregistrées");footer.Foreground=gold;}
    string[] Profiles=>[T("Clear 240","Net 240"),T("Balanced 144","Équilibre 144"),T("333 FPS","333 IPS"),T("Stock","Origine"),..draft.Profiles.Skip(4).Select(p=>p.Name)];
    string[] Tabs=>[T("Performance","Performance"),T("Visuals","Affichage"),T("Console","Console"),T("Activity","Historique"),T("Settings","Préférences"),T("Game settings","Options du jeu"),T("Profiles","Profils"),T("HUD & ping","Interface et ping"),T("Overlay","Superposition"),T("Servers","Serveurs")];
    public Shell(Preferences settings,Storage home,Action<Preferences> commit,Action launch,Action exit){
        store=home;save=commit;play=launch;quit=exit;
        Title="MW2 Control   /   Multiplayer (2009)";
        Icon=BitmapFrame.Create(new Uri("pack://application:,,,/Mark.ico"));
        FontFamily=new("Segoe UI");FontSize=14;
        Width=Math.Min(1048,SystemParameters.WorkArea.Width);
        Height=Math.Min(762,SystemParameters.WorkArea.Height);
        MinWidth=Math.Min(895,Width);MinHeight=Math.Min(595,Height);
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        UseLayoutRounding=true;
        PreviewKeyDown+=(_,e)=>{if(e.Key==Key.S && Keyboard.Modifiers==ModifierKeys.Control){
            if(Keyboard.FocusedElement is TextBox edit)edit.MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));
            Guard(()=>{if(tab==5)saveOptions?.Invoke();else Commit();});e.Handled=true;
        }};
        IsVisibleChanged+=(_,_)=>SyncServers();
        StateChanged+=(_,_)=>SyncServers();
        Closed+=(_,_)=>StopServers();
        LoadSettings(settings);
    }
    public void LoadSettings(Preferences prefs){
        draft=JsonSerializer.Deserialize<Preferences>(JsonSerializer.Serialize(prefs))!;dirty=false;Build();
    }
    void Commit(){
        draft.Validate();
        if(draft.Enabled && !draft.Confirmed){
            if(!Ask(T("Enable automatic live changes to the verified MW2 process? Third-party game changes carry an account risk on VAC servers. You can use Game settings with live changes off.",
               "Activer les modifications du processus MW2 vérifié ? Il existe un risque VAC. Les options du jeu restent accessibles sans activer cette fonction."))){
                draft.Enabled=false;Build();return;
            }
            draft.Confirmed=true;
        }
        var saved=JsonSerializer.Deserialize<Preferences>(JsonSerializer.Serialize(draft))!;
        save(saved);dirty=false;
        store.Record("Saved "+Profiles[draft.Active]+" • "+draft.Selected.Values.Count+" display settings");
        footer.Text=T("Saved  ·  "+Profiles[draft.Active],"Enregistré  ·  "+Profiles[draft.Active]);footer.Foreground=mute;
    }
    public static string PhaseLabel(Phase phase,bool fr){
        string[] en=["Paused","Waiting for MW2","Other unlocker open","Multiple MW2 games","Unknown game build","Game unavailable","Loading settings","Check settings","Profile verified","Game defaults"];
        string[] frs=["En pause","En attente de MW2","Autre outil actif","Plusieurs jeux actifs","Version inconnue","Jeu inaccessible","Chargement","À vérifier","Profil vérifié","Valeurs du jeu"];
        return (fr?frs:en)[(int)phase];
    }
    public void State(Monitor m,bool fault,string overlayStatus="Off"){
        if(overlayState!=null)overlayState.Text=overlayStatus;
        status.Text=PhaseLabel(m.State,draft.French);
        led.Foreground=m.State is Phase.Applied or Phase.Default?Hex(light?"157955":"66DDA7"):m.State is Phase.Waiting or Phase.Off?mute:gold;
        info.Text=fault?T("Profile file unreadable. Reset or import.","Fichier illisible. Réinitialisez le profil."):m.State switch{
            Phase.Waiting=>T("Watching Steam","Surveillance Steam"),
            Phase.Conflict=>T("Close the other app","Fermez l’autre outil"),
            Phase.Unsupported=>T("Changes blocked","Modifications bloquées"),
            Phase.Access=>T("Retrying…","Nouvel essai…"),
            Phase.Off=>T("Changes suspended","Modifications en pause"),
            _=>m.Verification+T(" settings"," options")};
        foreach(var kv in live){
            if(!m.Observed.TryGetValue(kv.Key,out var v)){kv.Value.Text="";continue;}
            var control=Catalogue.Controls[kv.Key];
            if(control.Kind==Kind.Boolean)v=v=="1"?T("On","Oui"):T("Off","Non");
            else if(control.Options is string[] choices && int.TryParse(v,out int ix)&&ix>=0&&ix<choices.Length)
                v=choices[ix].Split('|')[draft.French?1:0];
            kv.Value.Text=T("Live  ","Actuel  ")+v;
        }
    }
    void Build(){
        StopServers();
        light=draft.Theme==1 || (draft.Theme==2 && (int?)Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","AppsUseLightTheme",0)==1);
        Background=bg;Foreground=ink;live.Clear();
        var side=new DockPanel{Background=rail,Width=196,Margin=new(0)};
        var menu=Stack();menu.Margin=new(14,23,14,0);
        var logo=new Image{Source=Icon,Width=37,Height=37,Margin=M(2,0,10)};
        menu.Children.Add(Join(true,logo,Join(false,Txt("MW2",19,ink,true),Txt("C O N T R O L",10,mute,true))));
        menu.Children.Add(Txt(T("GAME OPTIONS","OPTIONS DU JEU"),10.5,mute,true,M(9,21,0,9)));
        string[] glyphs=["\uE9D9","\uE7F4","\uE756","\uE81C","\uE713","\uE9E9","\uE8F1","\uE701","\uE7C1","\uE950"];
        foreach(int i in new[]{0,9,8,7,1,5,6,2,3,4}){
            int page=i;var btn=Btn(Tabs[i],()=>Navigate(page),false,i==tab);
            var glyph=Txt(glyphs[i],16,i==tab?gold:mute,false,M(0,0,12));glyph.FontFamily=new("Segoe MDL2 Assets");
            btn.Content=Join(true,glyph,Txt(Tabs[i],14,i==tab?gold:mute,true));
            AutomationProperties.SetName(btn,Tabs[i]);btn.Background=i==tab?flat:Brushes.Transparent;
            btn.Padding=new(11,6,5,6);btn.MinHeight=33;btn.HorizontalContentAlignment=HorizontalAlignment.Left;
            btn.Margin=M(0,0,0,1);menu.Children.Add(btn);
        }
        var sidefoot=Join(false,Txt("MW2   /   2009",11,gold,true,M(0,0,0,6)),Txt(T("Multiplayer","Multijoueur"),15,ink,true),
            Txt("Steam  ·  x64",12,mute,false,M(0,3,0,18)),Join(true,led=Txt("●",11,mute,false,M(0,0,7)),status=Txt(T("Checking…","Vérification…"),12,ink,true)),info=Txt("",11.5,mute,false,M(0,3)));
        var sf=Box(sidefoot,bg,13);sf.Margin=new(12,0,12,18);
        DockPanel.SetDock(sf,Dock.Bottom);side.Children.Add(sf);
        side.Children.Add(new ScrollViewer{Content=menu,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled});
        var main=new DockPanel{Margin=new(28,23,28,21)};
        var launch=Btn(T("Launch MW2  ↗","Lancer MW2  ↗"),play);launch.VerticalAlignment=VerticalAlignment.Center;
        string caption=tab==9?T("MW2 US Dedi    /    Texas, USA    ·    Steam","MW2 US Dedi    /    Texas, États-Unis    ·    Steam"):
            (SampleConfig!=null?"3840 × 2160   /   240 Hz":Game.Display())+"    ·    "+
            (tab==5?T("Close MW2 before saving","Fermez MW2 avant d’enregistrer"):T("Display profile","Profil d’affichage"));
        var hd=Split(1,Join(false,Txt(Tabs[tab],28,ink,true),Txt(caption,12.5,mute,false,M(0,2))),launch,10);
        hd.Margin=M(0,0,0,20);DockPanel.SetDock(hd,Dock.Top);main.Children.Add(hd);
        var footerBtns=Join(true,Btn(draft.Enabled?T("Pause & restore","Pause et retour"):T("Enable live","Activer en direct"),()=>{draft.Enabled=!draft.Enabled;Commit();Build();}),
            Btn(draft.Enabled?T("Save & apply","Enregistrer"):T("Save profile","Enregistrer"),Commit,true));
        ((Button)footerBtns.Children[1]).Margin=M(8);
        var bottom=Split(1,footer=Txt(dirty?T("Unsaved changes","Modifications non enregistrées"):T("Saved locally","Enregistré localement")+"  ·  "+Profiles[draft.Active],13,dirty?gold:mute),footerBtns,12);
        if(tab!=5&&tab!=9){bottom.Margin=M(0,18);DockPanel.SetDock(bottom,Dock.Bottom);main.Children.Add(bottom);}
        var pagebody=Stack();
        if(tab<=2 || tab==7 || tab==8){
            var choices=new UniformGrid{Rows=1,Columns=5,Margin=M(0,0,0,17)};
            for(int i=0;i<4;i++){
                int index=i;
                var opt=Btn(Profiles[i],()=>{
                    draft.Active=index;
                    if(index==2)draft.Selected.Values["com_maxfps"]=333;
                    if(index==3)draft.Profiles[3]=Profile.Preset(3);
                    dirty=true;Build();
                },false,i==draft.Active);
                if(index==2)opt.ToolTip=T("Sets the cap to 333. Movement can vary with frame rate.","Fixe la limite à 333. Les mouvements peuvent varier selon les IPS.");
                opt.Margin=M(0,0,5);opt.Padding=new(3,9,3,9);choices.Children.Add(opt);
            }
            var mine=Btn(draft.Active>=4?Short(Profiles[draft.Active]):T("My profiles","Mes profils"),()=>Navigate(6),false,draft.Active>=4);
            mine.Padding=new(3,9,3,9);mine.Margin=M(0,0,5);
            choices.Children.Add(mine);
            pagebody.Children.Add(choices);
        }
        overlayState=null;
        pagebody.Children.Add(tab switch{0=>Performance(),1=>Visuals(),2=>ConsolePage(),3=>Activity(),5=>OptionPage(main),6=>ProfilePage(),7=>Visuals(true),8=>OverlayEditor(),9=>ServersPage(),_=>Settings()});
        main.Children.Add(new ScrollViewer{Content=pagebody,VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled});
        var layout=Split(-1,side,main);layout.Background=bg;Content=layout;
        SyncServers();
    }
    FrameworkElement Performance(){
        var p=draft.Selected;
        FrameworkElement Control(Setting d,double step){
            double fallback=d.Name switch{"cg_fov"=>65,"com_maxfps"=>85,_=>1};
            var label=Txt(p.Get(d.Name,T("Game","Jeu")),27,gold,true);
            var sub=Txt("",11.5,mute);
            live[d.Name]=sub;
            var slider=new Slider{Minimum=d.Low,Maximum=d.High,TickFrequency=step,
                Value=p.Values.GetValueOrDefault(d.Name,fallback),IsSnapToTickEnabled=true,IsMoveToPointEnabled=true,
                Foreground=accent,Background=flat,Margin=M(0,8,0,4)};
            AutomationProperties.SetName(slider,T(d.En,d.Fr));
            var val=Field(p.Get(d.Name,""));val.Width=64;val.FontSize=13;val.TextAlignment=TextAlignment.Center;
            val.ToolTip=$"{d.Low} – {d.High}";AutomationProperties.SetName(val,T(d.En,d.Fr));
            bool sync=false;
            void Update(double? value){
                sync=true;
                if(value!=null){p.Values[d.Name]=value.Value;slider.Value=value.Value;}
                else p.Values.Remove(d.Name);
                val.Text=p.Get(d.Name,"");label.Text=p.Get(d.Name,T("Game","Jeu"));
                sync=false;Changed();
            }
            slider.ValueChanged+=(_,_)=>{if(!sync)Update(Math.Round(slider.Value,3));};
            void FromText(){
                if(val.Text==p.Get(d.Name,""))return;
                if(val.Text.Trim()=="")Update(null);
                else if(double.TryParse(val.Text.Replace(',','.'),NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out double v)&&d.Valid(v))Update(v);
                else val.Text=p.Get(d.Name,"");
            }
            val.LostKeyboardFocus+=(_,_)=>FromText();
            val.KeyDown+=(_,e)=>{if(e.Key==Key.Enter)FromText();};
            var reset=Btn("Auto",()=>Update(null));reset.Margin=M(6);reset.Padding=new(9,5,9,5);
            var box=Box(Join(false,Split(1,Txt(T(d.En,d.Fr),14,ink,true),sub),Split(1,label,Join(true,val,reset),6),slider,
                Split(1,Txt(d.Format(d.Low),11.5,mute),Txt(d.Format(d.High),11.5,mute))),panel,13);
            box.Margin=M(0,0,10,10);return box;
        }
        var cards=new UniformGrid{Columns=2,Margin=M(0,0,-5)};
        for(int i=0;i<4;i++)cards.Children.Add(Control(Catalogue.All[i],i==2?.01:1));
        var hz=Btn(T("Match Hz","Fréquence"),MatchHz);hz.Margin=M(0,0,7);
        hz.ToolTip=T("Use the saved MW2 refresh rate as your FPS cap.","Utilisez la fréquence enregistrée du jeu.");
        return Join(false,cards,PingPicker(),Box(Split(1,Join(false,Txt(T("Session controls","Paramètres de session"),14,ink,true),
            Txt(T("Auto uses MW2’s own value. Save to apply this profile whenever you play.",
                  "Auto conserve la valeur du jeu. Enregistrez le profil pour le lancement."),12.5,mute,false,M(0,4))),
            Join(true,hz,Btn(draft.Active>=4?T("Clear","Vider"):T("Reset preset","Réinitialiser"),ResetPreset)),15),rail,12),
            Txt(T("Third-party tools can put a VAC account at risk. No tool can guarantee immunity.",
                  "Les outils tiers peuvent entraîner une sanction VAC. Aucune garantie de sécurité."),12,mute,false,M(2,12)));
    }
    void ResetPreset(){
        if(draft.Active>=4)draft.Selected.Values.Clear();
        else draft.Profiles[draft.Active]=Profile.Preset(draft.Active);
        dirty=true;Build();
    }
    FrameworkElement PingPicker(){
        var group=Stack(true);int mode=draft.Selected.PingMode();
        var labels=new[]{"Auto",T("Bars","Barres"),T("Numbers","Chiffres")};
        for(int i=0;i<labels.Length;i++){
            int choice=i;
            var button=Btn(labels[i],()=>{
                draft.Selected.SetPing(choice);dirty=true;Build();
            },choice==mode);
            button.Margin=M(5);button.Padding=new(12,7,12,7);
            AutomationProperties.SetName(button,labels[i]+" "+T("scoreboard ping","ping du tableau"));
            group.Children.Add(button);
        }
        var text=Join(false,Txt(T("Scoreboard ping","Ping du tableau"),14,ink,true),Txt(
            T("Numbers show the game’s ping in ms.","Les chiffres indiquent le ping du jeu en ms."),12,mute));
        var box=Box(Split(1,text,group,5),panel,13);
        box.Margin=M(0,0,5,10);return box;
    }
    FrameworkElement Visuals(bool hud=false){
        var grid=new UniformGrid{Columns=2,Margin=M(0,0,-4)};
        var profile=draft.Selected;
        foreach(var d in hud?Catalogue.All.Skip(18).Prepend(Catalogue.Controls["cg_drawFPS"]):Catalogue.All.Skip(4).Take(12)){
            if(Profile.OverlayKey(d.Name)){
                var quick=Box(Split(1,Join(false,Txt(T(d.En,d.Fr),13,ink,true),Txt(T("Overlay","Superposition"),11,mute)),
                    Btn(profile.Values.GetValueOrDefault(d.Name)==1?T("On  ›","Oui  ›"):T("Off  ›","Non  ›"),()=>Navigate(8),false,profile.Values.GetValueOrDefault(d.Name)==1),6),panel,9,8);
                quick.Margin=M(0,0,9,7);grid.Children.Add(quick);continue;
            }
            if(d.Kind is Kind.Float or Kind.Integer){
                var valBox=Field(profile.Get(d.Name,""));valBox.Width=63;valBox.TextAlignment=TextAlignment.Center;
                AutomationProperties.SetName(valBox,T(d.En,d.Fr));
                valBox.LostKeyboardFocus+=(_,_)=>{
                    if(valBox.Text==profile.Get(d.Name,""))return;
                    if(valBox.Text.Length==0)profile.Values.Remove(d.Name);
                    else if(double.TryParse(valBox.Text.Replace(',','.'),NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out double v)&&d.Valid(v))profile.Values[d.Name]=v;
                    else{valBox.Text=profile.Get(d.Name,"");return;}
                    Changed();
                };
                valBox.KeyDown+=(_,e)=>{if(e.Key==Key.Enter)valBox.MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));};
                var restore=Btn("Auto",()=>{profile.Values.Remove(d.Name);valBox.Text="";Changed();});restore.Margin=M(5);restore.Padding=new(7,5,7,5);
                var b=Box(Split(1,Join(false,Txt(T(d.En,d.Fr),13,ink,true),Txt($"{d.Low} – {d.High}",11.5,mute)),Join(true,valBox,restore),4),panel,8,8);
                b.Margin=M(0,0,9,8);grid.Children.Add(b);continue;
            }
            string[] choices=d.Options??["Off|Non","On|Oui"];
            var liveVal=Txt("",11,mute);live[d.Name]=liveVal;
            string Label()=>profile.Values.TryGetValue(d.Name,out var v)?choices[(int)v].Split('|')[draft.French?1:0]:T("Game","Jeu");
            var val=Btn(Label()+"  ▾",()=>{});
            val.Padding=new(9,7,9,7);
            val.Foreground=profile.Values.ContainsKey(d.Name)?gold:ink;
            var ctx=new ContextMenu{PlacementTarget=val,Placement=PlacementMode.Bottom};
            val.Click+=(_,_)=>{
                ctx.Items.Clear();
                for(int j=-1;j<choices.Length;j++){
                    int n=j;
                    var option=new MenuItem{Header=j<0?T("Game default","Valeur du jeu"):choices[j].Split('|')[draft.French?1:0],IsChecked=profile.Values.GetValueOrDefault(d.Name,-1)==j};
                    option.Click+=(_,_)=>{
                        if(n<0)profile.Values.Remove(d.Name);else profile.Values[d.Name]=n;
                        val.Content=Label()+"  ▾";val.Foreground=n<0?ink:gold;Changed();
                    };
                    ctx.Items.Add(option);
                }
                ctx.IsOpen=true;
            };
            string name=T(d.En,d.Fr);AutomationProperties.SetName(val,name);
            var text=Join(false,Txt(name,13.5,ink,true),liveVal);text.VerticalAlignment=VerticalAlignment.Center;
            var block=Box(Split(1,text,val,3),panel,9,8);block.ToolTip=d.Name;block.Margin=M(0,0,9,7);
            grid.Children.Add(block);
        }
        if(hud)return Join(false,PingPicker(),grid,Txt(T("Bar settings only affect the scale. Safe area controls HUD margins.",
            "Les barres modifient uniquement l’échelle. La zone sûre règle les marges."),12,mute));
        return Join(false,grid,Txt(T("Game preserves the original setting. Detail maps also affect textures beyond camo.",
             "Jeu conserve la valeur d’origine. Les textures de détail affectent aussi les surfaces."),12.5,mute,false,M(0,5)));
    }
    FrameworkElement ConsolePage(){
        var output=Txt(T("Try  set com_maxfps 240   ·   get cg_fov   ·   reset r_glow",
            "Essayez  set com_maxfps 240   ·   get cg_fov   ·   reset r_glow"),13,mute,false,M(0,6,0,16));
        var cmd=Field();var search=Field();
        var rows=new ListBox{Background=panel,Foreground=ink,BorderThickness=new(0),Height=255,HorizontalContentAlignment=HorizontalAlignment.Stretch};
        var count=Txt("",12,mute);
        void List(){
            rows.Items.Clear();
            var q=search.Text.Trim();
            foreach(var pair in Catalogue.Reference.Where(x=>x.Key.Contains(q,StringComparison.OrdinalIgnoreCase))
                      .OrderByDescending(x=>Catalogue.Controls.ContainsKey(x.Key)).ThenBy(x=>x.Key)){
                var key=pair.Key;
                bool supported=Catalogue.Controls.ContainsKey(key);
                var value=Txt("",11.5,mute);if(supported)live[key]=value;
                string reference=supported?draft.Selected.Get(key,T("Game","Jeu")):pair.Value;
                var caption=Split(.55,Txt(key,13,supported?gold:ink,true),Split(1,value,Txt(reference,12,mute)),12);
                caption.Margin=new(5,3,5,3);
                rows.Items.Add(new ListBoxItem{Content=caption,Tag=key,ToolTip=pair.Value,Foreground=ink});
            }
            count.Text=rows.Items.Count.ToString("N0",CultureInfo.GetCultureInfo("en-US"))+"  /  "+Catalogue.Reference.Count;
        }
        int cursor=history.Count;
        void Execute(){
            try{
                var result=Command.Run(draft.Selected,cmd.Text,draft.French);
                if(!cmd.Text.TrimStart().StartsWith("get ",StringComparison.OrdinalIgnoreCase)&&cmd.Text.Trim().Contains(' '))Changed();
                output.Text=result;output.Foreground=gold;
                history.Add(cmd.Text);if(history.Count>60)history.RemoveAt(0);
                cursor=history.Count;cmd.Clear();List();
            }catch(InvalidDataException){
                output.Text=T("Check the setting name and range. Only gold entries can be edited.","Vérifiez le nom et la plage. Seules les entrées dorées sont modifiables.");
                output.Foreground=gold;
            }
        }
        cmd.KeyDown+=(_,e)=>{
            if(e.Key==Key.Enter)Execute();
            if(e.Key is Key.Up or Key.Down){
                cursor=Math.Clamp(cursor+(e.Key==Key.Up?-1:1),0,history.Count);
                cmd.Text=cursor==history.Count?"":history[cursor];cmd.CaretIndex=cmd.Text.Length;e.Handled=true;
            }
        };
        rows.SelectionChanged+=(_,_)=>{
            if(rows.SelectedItem is ListBoxItem it && it.Tag is string key){
                cmd.Text=Catalogue.Controls.ContainsKey(key)?"set "+key+" "+draft.Selected.Get(key,""):"get "+key;
                cmd.CaretIndex=cmd.Text.Length;cmd.Focus();
            }
        };
        search.TextChanged+=(_,_)=>List();List();
        AutomationProperties.SetName(cmd,"Command");AutomationProperties.SetName(search,"Search");
        return Join(false,Split(1,cmd,Btn(T("Run","Exécuter"),Execute),8),output,
            Split(1,Txt(T("Search display settings and game variables","Rechercher une variable"),14,ink,true,M(0,0,0,7)),count),
            search,Box(rows,panel,6),
            Txt(T("Gold entries edit this preset. Other rows show reference data. Save to apply.",
                "Les lignes dorées modifient ce profil. Les autres sont en lecture seule. Enregistrez pour appliquer."),12,mute,false,M(0,9)));
    }
    FrameworkElement Activity(){
        string[] lines=File.Exists(store.Log)?File.ReadLines(store.Log).TakeLast(80).Reverse().ToArray():[];
        var terminal=Txt(lines.Length==0?T("No activity yet.","Aucun événement."):string.Join("\n",lines),13,mute);
        terminal.FontFamily=new("Consolas");terminal.LineHeight=23;
        var hd=Split(1,Txt(T("Profile verification and recent sessions","Vérification et sessions récentes"),15,ink,true),Btn(T("Refresh","Actualiser"),Build),10);
        hd.Margin=M(0,0,0,13);
        return Join(false,hd,Box(terminal,panel),Txt(T("Local log   ·   No player data","Journal local   ·   Aucune donnée de joueur"),12,mute,false,M(0,12)));
    }
    FrameworkElement Settings(){
        var list=Stack();
        void Row(string name,UIElement item){
            var box=Box(Split(1,Txt(name,13.5,ink,true),item,10),panel,11,8);
            box.Margin=M(0,0,0,8);list.Children.Add(box);
        }
        void Toggle(string name,bool value,Action<bool> action){
            var b=Btn(value?T("On","Oui"):T("Off","Non"),()=>{action(!value);Build();},false,value);b.MinWidth=80;Row(name,b);
        }
        Row(T("Steam game","Jeu Steam")+"   ·   "+InstallStatus(),Join(true,
            Btn(T("Detect","Détecter"),()=>ChooseGame(false)),Btn(T("Browse…","Parcourir…"),()=>ChooseGame(true))));
        Row(T("Display mode","Mode d’affichage"),Btn(T("Game settings  ›","Options du jeu  ›"),()=>Navigate(5)));
        Toggle(T("Watch for MW2 at Windows sign-in","Démarrage à l’ouverture de session"),Startup.Enabled,Startup.Set);
        Toggle(T("Close window to the system tray","Réduire dans la zone de notification"),draft.Tray,v=>{draft.Tray=v;dirty=true;});
        Toggle(T("Desktop notifications","Notifications"),draft.Notify,v=>{draft.Notify=v;dirty=true;});
        Row(T("Theme","Thème"),Btn(new[]{T("Dark","Sombre"),T("Light","Clair"),T("System","Système")}[draft.Theme]+"  ›",()=>{draft.Theme=(draft.Theme+1)%3;dirty=true;Build();}));
        Row(T("Language","Langue"),Btn(draft.French?"Français  ›":"English  ›",()=>{draft.French=!draft.French;dirty=true;Build();}));
        var export=Btn(T("Export","Exporter"),()=>{
            var d=new SaveFileDialog{FileName="MW2 Control "+Profiles[draft.Active]+".json",Filter="Profile|*.json"};
            if(d.ShowDialog()==true){draft.Selected.Validate();Storage.Export(d.FileName,draft.Selected);}
        });export.Margin=M(7);
        Row(T("Current profile","Profil actuel")+"    /    "+Profiles[draft.Active],Join(true,Btn(T("Import","Importer"),()=>{
            var dialog=new OpenFileDialog{Filter="Profile|*.json"};
            if(dialog.ShowDialog()!=true)return;
            var p=Storage.Read<Profile>(dialog.FileName);p.Validate();
            if(draft.Active>=4)p.Name=draft.Selected.Name;
            else p.Name="";
            draft.Profiles[draft.Active]=p;dirty=true;Build();
        }),export));
        Row(T("Background service","Application en arrière-plan"),Btn(T("Exit and restore","Quitter et rétablir"),quit));
        list.Children.Add(Txt(T("MW2 Control 1.4.0   ·   Steam build 25374019","MW2 Control 1.4.0   ·   Steam 25374019"),12,mute,false,M(0,12)));
        return list;
    }
    internal void PreviewTab(int i){tab=i;Build();}
}
