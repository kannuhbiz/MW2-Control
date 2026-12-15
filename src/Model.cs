global using System;
global using System.Collections.Generic;
global using System.IO;
global using System.Linq;
global using System.Globalization;
global using System.Diagnostics;
using System.Text;
using System.Text.Json;

namespace MW2Control;

internal enum Kind : byte { Boolean=0, Float=1, Integer=5, Enum=6 }
internal record Setting(string Name, int Slot, Kind Kind, double Low, double High, string En, string Fr,
    string[]? Options=null) {
    public int Width => Kind == Kind.Boolean ? 1 : 4;
    public bool Valid(double val) => double.IsFinite(val) && val>=Low && val<=High &&
        (Kind==Kind.Float || Math.Truncate(val)==val);
    public int Pack(double v) {
        if(!Valid(v)) throw new ArgumentOutOfRangeException(Name);
        return Kind==Kind.Float ? BitConverter.SingleToInt32Bits((float)v) : (int)v;
    }
    public double Unpack(int v) => Kind==Kind.Float ? BitConverter.Int32BitsToSingle(v) : v;
    public string Format(double val) => val.ToString("0.###",CultureInfo.InvariantCulture);
}
internal static class Catalogue {
    // Only display controls on the installed September 2026 x64 IW4 multiplayer image.
    // Game data in this workspace, cross-checked with Anders Blomqvist v1.3 for FPS and FOV.
    public static readonly Setting[] All = {
        new("com_maxfps",0x1d260a8,Kind.Integer,60,500,"Frame limit","Limite d’images"),
        new("cg_fov",0x809c78,Kind.Float,65,130,"Field of view","Champ de vision"),
        new("cg_fovScale",0x809c88,Kind.Float,.5,2,"FOV scale","Échelle du champ de vision"),
        new("cg_fovMin",0x809c80,Kind.Float,1,120,"Minimum FOV","Champ de vision minimum"),
        new("r_glow",0x8cf7d78,Kind.Boolean,0,1,"Glow","Halo"),
        new("r_distortion",0x8cf78c0,Kind.Boolean,0,1,"Distortion","Distorsion"),
        new("r_dof_enable",0x8cf7910,Kind.Boolean,0,1,"Depth of field","Profondeur de champ"),
        new("r_fog",0x8cf7c08,Kind.Boolean,0,1,"Fog","Brouillard"),
        new("r_filmUseTweaks",0x8cf7950,Kind.Boolean,0,1,"Film effects","Effets cinéma"),
        new("r_lightMap",0x8cf7a70,Kind.Enum,0,4,"Light map","Éclairage",
            ["Inverted|Inversé","Normal|Normal","Extra bright|Clair","Very bright|Très clair","Full bright|Pleine lumière"]),
        new("r_specularMap",0x8cf7880,Kind.Enum,0,2,"Specular map","Reflets",["Off|Non","Normal|Normal","Chrome|Chrome"]),
        new("fx_marks",0x1754e28,Kind.Boolean,0,1,"Impact marks","Impacts"),
        new("cg_brass",0x809bb8,Kind.Boolean,0,1,"Ejected casings","Douilles"),
        new("r_detail",0x8cf7db0,Kind.Boolean,0,1,"Surface detail","Détails de surface"),
        new("r_detailMap",0x8cf78a8,Kind.Enum,0,1,"Detail map / camo","Textures de détail",["Off|Non","Normal|Normal"]),
        new("cg_drawFPS",0x6d4008,Kind.Enum,0,1,"FPS counter","Compteur d’IPS",["Off|Non","On|Oui"]),
        new(Profile.Graph,0x80e5f8,Kind.Boolean,0,1,"Ping bars","Barres de ping"),
        new(Profile.Text,0x80e5c0,Kind.Boolean,0,1,"Numeric ping","Ping numérique"),
        new("cg_ScoresPing_MaxBars",0x80e600,Kind.Integer,4,10,"Number of bars","Nombre de barres"),
        new("cg_ScoresPing_Interval",0x80e608,Kind.Integer,10,150,"Milliseconds per bar","ms par barre"),
        new("drawLagometer",0x809ce8,Kind.Boolean,0,1,"Network graph","Graphe réseau"),
        new("cg_drawFriendlyNames",0x809e18,Kind.Boolean,0,1,"Teammate names","Noms des alliés"),
        new("cg_drawMantleHint",0x809aa0,Kind.Boolean,0,1,"Climb hints","Aide au franchissement"),
        new("cg_drawBreathHint",0x809a98,Kind.Boolean,0,1,"Breath hints","Aide à la respiration"),
        new("cg_drawCrosshair",0x809990,Kind.Boolean,0,1,"Crosshair","Réticule"),
        new("cg_crosshairDynamic",0x809a80,Kind.Boolean,0,1,"Dynamic crosshair","Réticule dynamique"),
        new("cg_drawDamageDirection",0x809ae0,Kind.Boolean,0,1,"Damage direction","Direction des dégâts"),
        new("safeArea_horizontal",0x81a840,Kind.Float,.8,1,"Horizontal safe area","Zone horizontale"),
        new("safeArea_vertical",0x81a848,Kind.Float,.8,1,"Vertical safe area","Zone verticale")
    };
    public static readonly Dictionary<string,Setting> Controls=All.ToDictionary(s=>s.Name,StringComparer.OrdinalIgnoreCase);
    public static readonly Dictionary<string,string> Reference=Load();
    static Dictionary<string,string> Load(){
        using var reader=new StreamReader(typeof(Catalogue).Assembly.GetManifestResourceStream("MW2Control.Catalogue.tsv")!);
        var result=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
        while(reader.ReadLine() is string line){
            var items=line.Split('\t');
            result[items[0]]=items[1]+(items[2].Length==0?"":"   ·   "+items[2]);
        }
        return result;
    }
}

internal sealed class Profile {
    public const string Graph="cg_scoreboardPingGraph",Text="cg_scoreboardPingText";
    public int PingMode()=>!Values.ContainsKey(Text)?0:Values[Text]==1?2:1;
    public void SetPing(int mode){
        if(mode is <0 or >2)throw new InvalidDataException("Invalid ping display.");
        if(mode==0){Values.Remove(Text);Values.Remove(Graph);return;}
        Values[Text]=mode==2?1:0;Values[Graph]=mode==1?1:0;
    }
    public string Name {get;set;}="";
    public Dictionary<string,double> Values {get;set;}=new();
    public Profile Copy()=>new(){Values=new(Values),Name=Name};
    // Preserve legacy profiles while drawing these two indicators in our own window.
    public static bool OverlayKey(string key)=>key is "cg_drawFPS" or "drawLagometer";
    [System.Text.Json.Serialization.JsonIgnore] public bool Frames=>Values.GetValueOrDefault("cg_drawFPS")==1;
    [System.Text.Json.Serialization.JsonIgnore] public bool Network=>Values.GetValueOrDefault("drawLagometer")==1;
    [System.Text.Json.Serialization.JsonIgnore] public int NativeCount=>Values.Keys.Count(k=>!OverlayKey(k));
    public static Profile Preset(int ix){
        Profile p=new();
        if(ix==3) return p;
        p.Values["com_maxfps"]=ix switch{1=>144,2=>333,_=>240};
        p.Values["cg_fov"]=80;
        if(ix!=1) foreach(string key in new[]{"r_glow","r_distortion","r_dof_enable"}) p.Values[key]=0;
        return p;
    }
    public void Validate(){
        if(Name is null || Name.Length>24 || Name.Any(char.IsControl) || Name.IndexOfAny(Path.GetInvalidFileNameChars())>=0)
            throw new InvalidDataException("Choose a profile name with up to 24 characters.");
        if(Values==null || Values.Any(kv=>!Catalogue.Controls.TryGetValue(kv.Key,out var d)||d.Name!=kv.Key||!d.Valid(kv.Value)))
            throw new InvalidDataException("Invalid or unsupported display setting.");
        if(Values.TryGetValue("cg_fov",out var f) && Values.TryGetValue("cg_fovMin",out var m) && m>f)
            throw new InvalidDataException("The minimum FOV exceeds the field of view.");
        if(Values.ContainsKey(Text)!=Values.ContainsKey(Graph) || (Values.ContainsKey(Text)&&Values[Text]+Values[Graph]!=1))
            throw new InvalidDataException("Choose either bars or numeric ping.");
    }
    public string Get(string key,string fallback="—")=>Values.TryGetValue(key,out double v)?Catalogue.Controls[key].Format(v):fallback;
}

internal sealed class Preferences {
    public OverlayOptions Overlay {get;set;}=new();
    public bool French {get;set;}
    public int Theme {get;set;}
    public bool Tray {get;set;}=true;
    public bool Notify {get;set;}=true;
    public bool Enabled {get;set;}
    public string GamePath {get;set;}="";
    public bool Confirmed {get;set;}
    public int Active {get;set;}
    public Profile[] Profiles {get;set;}=[Profile.Preset(0),Profile.Preset(1),Profile.Preset(2),Profile.Preset(3)];
    [System.Text.Json.Serialization.JsonIgnore] public Profile Selected=>Profiles[Active];
    public void Validate(){
        (Overlay??throw new InvalidDataException()).Validate();
        if(GamePath==null || (GamePath.Length>0 && !SteamInstall.IsLocalGame(GamePath))) throw new InvalidDataException("Invalid game path.");
        if(Profiles is not {Length:>=4 and <=12} || Active<0 || Active>=Profiles.Length || Theme is <0 or >2) throw new InvalidDataException();
        foreach(var p in Profiles) (p??throw new InvalidDataException()).Validate();
        if(Profiles.Skip(4).Any(p=>String.IsNullOrWhiteSpace(p.Name)))throw new InvalidDataException("Name your custom profiles.");
    }
    public void Duplicate(string name){
        var p=Selected.Copy();p.Name=name.Trim();p.Validate();
        if(p.Name.Length==0||Profiles.Length>=12||Profiles.Any(x=>x.Name.Equals(p.Name,StringComparison.OrdinalIgnoreCase)))
            throw new InvalidDataException("Choose a unique name. Up to eight custom profiles are supported.");
        Active=Profiles.Length;Profiles=[..Profiles,p];
    }
    public void RemoveCustom(){
        if(Active<4)throw new InvalidOperationException();
        Profiles=Profiles.Where((_,i)=>i!=Active).ToArray();Active=0;
    }
}

internal sealed class Storage(string root) {
    public static readonly string Home=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"MW2Control");
    static readonly JsonSerializerOptions Json=new(){WriteIndented=true,MaxDepth=12,
        UnmappedMemberHandling=System.Text.Json.Serialization.JsonUnmappedMemberHandling.Disallow};
    public string Config=>Path.Combine(root,"profiles.json");
    public string Log=>Path.Combine(root,"activity.log");
    public static T Read<T>(string file) where T:class{
        if(new FileInfo(file).Length>65536) throw new InvalidDataException("Profile is too large.");
        return JsonSerializer.Deserialize<T>(File.ReadAllText(file),Json)??throw new InvalidDataException();
    }
    public Preferences Load(){
        if(!File.Exists(Config))return new();
        var p=Read<Preferences>(Config); p.Validate();return p;
    }
    public static void Export<T>(string path,T value){
        var tmp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        try {
            File.WriteAllText(tmp,JsonSerializer.Serialize(value,Json),new UTF8Encoding(false));
            if(File.Exists(path))File.Replace(tmp,path,path+".bak");else File.Move(tmp,path);
        } finally {if(File.Exists(tmp))File.Delete(tmp);}
    }
    public void Save(Preferences p){p.Validate(); Directory.CreateDirectory(root);Export(Config,p);}
    public void Record(string line){
        try {
            Directory.CreateDirectory(root);
            if(File.Exists(Log) && new FileInfo(Log).Length>96*1024) File.Move(Log,Log+".old",true);
            File.AppendAllText(Log,DateTime.Now.ToString("yyyy-MM-dd  HH:mm:ss")+"   "+line+Environment.NewLine);
        } catch(Exception ex) when(ex is UnauthorizedAccessException or IOException) {}
    }
}

internal static class Command {
    // Parse only local display options. There is no interpreter or passthrough to the game.
    public static string Run(Profile p,string input,bool fr){
        var words=input.Split(' ',StringSplitOptions.RemoveEmptyEntries|StringSplitOptions.TrimEntries);
        if(words.Length==0||words.Length>3) throw new InvalidDataException();
        string verb=words.Length==1?"get":words[0].ToLowerInvariant();
        string key=words.Length==1?words[0]:words[1];
        if(!Catalogue.Controls.TryGetValue(key,out var d)){
            if(verb=="get" && words.Length<=2 && Catalogue.Reference.TryGetValue(key,out string? reference))
                return key+"   "+reference+(fr?"   (référence)":"   (reference)");
            throw new InvalidDataException();
        }
        if(verb=="set" && words.Length==3 && double.TryParse(words[2].Replace(',','.'), NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out double v) && d.Valid(v)){
            var next=p.Copy();
            if(d.Name is Profile.Graph or Profile.Text)next.SetPing((d.Name==Profile.Text)==(v==1)?2:1);
            else next.Values[d.Name]=v;
            next.Validate();p.Values=next.Values;
        } else if(verb=="reset" && words.Length==2){
            if(d.Name is Profile.Graph or Profile.Text)p.SetPing(0);else p.Values.Remove(d.Name);
        }
        else if(verb!="get"||words.Length>2)throw new InvalidDataException();
        return d.Name+"   "+p.Get(d.Name,fr?"Jeu":"Game");
    }
}
