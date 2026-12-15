using System.Text;
using System.Text.RegularExpressions;
using System.Security.Cryptography;

namespace MW2Control;

internal sealed record Option(string Key,string En,string Fr,decimal Min,decimal Max,int Places=0){
    internal bool Switch=>Min==0&&Max==1&&Places==0;
    internal string Parse(string input){
        if(!decimal.TryParse(input.Replace(',','.'),NumberStyles.AllowDecimalPoint,CultureInfo.InvariantCulture,out decimal n)||
           n<Min || n>Max || decimal.Round(n,Places)!=n)
            throw new InvalidDataException($"{Key}  ·  {Min} – {Max}  ·  {Places} decimals");
        return n.ToString("0.####",CultureInfo.InvariantCulture);
    }
}

// Replace only a supported configuration value or the key of a single-action binding.
// The single-byte representation preserves comments, encoding and line endings.
internal sealed class GameOptions {
    internal const string DisplayKey="r_displayMode";
    internal static readonly (string Value,string En,string Fr)[] DisplayModes=[
        ("fullscreen","Fullscreen","Plein écran"),
        ("windowed (no border)","Borderless","Sans bordure"),
        ("windowed","Windowed","Fenêtré")
    ];
    internal static string DisplayValue(string input){
        foreach(var choice in DisplayModes)
            if(String.Equals(choice.Value,input,StringComparison.OrdinalIgnoreCase))return choice.Value;
        throw new InvalidDataException("Unsupported display mode.");
    }
    internal static readonly Option[] Fields=[
        new("sensitivity","Sensitivity","Sensibilité",.1m,30,3),
        new("m_filter","Mouse smoothing","Lissage souris",0,1),
        new("cl_mouseAccel","Mouse acceleration","Accélération souris",0,5,3),
        new("snd_volume","Master volume","Volume général",0,1,2),
        new("snd_cinematicVolumeScale","Cinematic volume","Volume des vidéos",0,1,2),
        new("snd_enableEq","Audio EQ","Égaliseur",0,1),
        new("cg_chatHeight","Chat lines","Lignes de chat",0,8),
        new("cg_chatTime","Chat duration (ms)","Durée du chat (ms)",1000,30000),
        new("con_gameMsgWindow0LineCount","Feed lines","Lignes du journal",1,9),
        new("con_gameMsgWindow0MsgTime","Feed duration (s)","Durée du journal (s)",1,15,1),
        new("cg_blood","Blood effects","Effets de sang",0,1),
        new("cg_drawFPSLabels","FPS labels","Libellés IPS",0,1),
        new("r_vsync","VSync","Synchro verticale",0,1),
        new("sm_enable","Shadows","Ombres",0,1),
        new("r_gamma","Brightness (gamma)","Luminosité (gamma)",.5m,2,2),
        new("r_drawSun","Sun effects","Effets du soleil",0,1)
    ];
    readonly byte[] source;
    readonly string path;
    readonly Dictionary<string,Group> positions=new();
    readonly Dictionary<string,Group> keyTokens=new();
    readonly HashSet<string> occupied=new(StringComparer.OrdinalIgnoreCase);
    internal Dictionary<string,string> Bindings {get;}=new();
    internal static readonly Dictionary<string,string> Actions=new(StringComparer.OrdinalIgnoreCase){
        ["+forward"]="Forward|Avancer",["+back"]="Back|Reculer",["+moveleft"]="Move left|Gauche",
        ["+moveright"]="Move right|Droite",["+gostand"]="Jump|Saut",["togglecrouch"]="Crouch|Accroupi",
        ["toggleprone"]="Prone|À plat ventre",["+breath_sprint"]="Sprint|Sprint",
        ["+activate"]="Interact|Interagir",["+scores"]="Scoreboard|Scores",
        ["chatmodepublic"]="Public chat|Chat public",["chatmodeteam"]="Team chat|Chat équipe",
        ["+talk"]="Voice chat|Chat vocal",["+reload"]="Reload|Recharger",["+melee"]="Melee|Mêlée",
        ["+attack"]="Fire|Tirer",["+speed_throw"]="Aim|Viser",["weapnext"]="Cycle|Changer",
        ["+frag"]="Equipment 1|Équipement 1",["+smoke"]="Equipment 2|Équipement 2",
        ["+actionslot 1"]="Slot 1|Action 1",["+actionslot 2"]="Slot 2|Action 2",
        ["+actionslot 3"]="Slot 3|Action 3",["+actionslot 4"]="Slot 4|Action 4"
    };
    internal static readonly string[] Keys=[.. "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789".Select(c=>c.ToString()),
        "SPACE","TAB","CTRL","SHIFT","ALT","CAPSLOCK","ENTER","BACKSPACE","UPARROW","DOWNARROW","LEFTARROW","RIGHTARROW",
        "MOUSE1","MOUSE2","MOUSE3","MOUSE4","MOUSE5","MWHEELUP","MWHEELDOWN"];
    internal IEnumerable<string> Available=>Keys.Where(k=>!occupied.Contains(k));
    public IReadOnlyDictionary<string,string> Values=>positions.ToDictionary(x=>x.Key,x=>x.Value.Value);
    public GameOptions(string cfg){
        path=cfg;
        source=Read(path);
        string text=Encoding.Latin1.GetString(source);
        if(text.Contains('\0'))throw new InvalidDataException("Unsupported config format.");
        var lines=Regex.Matches(text,@"^[ \t]*(bind|bind2|unbind)[ \t]+(""[^""\r\n]+""|[^ \t\r\n]+)[ \t]*([^\r\n]*)",RegexOptions.IgnoreCase|RegexOptions.Multiline|RegexOptions.CultureInvariant);
        foreach(var group in lines.Cast<Match>().GroupBy(m=>m.Groups[2].Value.Trim('"').ToUpperInvariant())){
            var first=group.First();
            var token=first.Groups[2];
            string arg=first.Groups[3].Value.Trim();
            if(group.Count()!=1 || first.Groups[1].Value!="bind" || token.Value.StartsWith('"') || !Keys.Contains(group.Key)
                || arg.Length<3 || arg[0]!='"' || arg[^1]!='"' || !Actions.ContainsKey(arg[1..^1])){
                occupied.Add(group.Key);continue;
            }
            keyTokens[group.Key]=token;Bindings[group.Key]=arg[1..^1];
        }
        // A UTF-8 BOM can precede the first stanza. Keep its raw bytes in the buffer.
        var quoted=new Regex(@"\G""([^""\r\n]+)""[ \t]*(?://[^\r\n]*)?(?=\r?\n|\z)");
        foreach(var key in Fields.Select(d=>d.Key).Append(DisplayKey)){
            var matches=Regex.Matches(text,@"^(?:\xEF\xBB\xBF)?[ \t]*seta?[ \t]+"+Regex.Escape(key)+@"(?=[ \t\r\n]|\z)[ \t]*([^\r\n]*)",RegexOptions.IgnoreCase|RegexOptions.Multiline|RegexOptions.CultureInvariant);
            if(matches.Count!=1)continue;
            var m=matches[0].Groups[1];
            var result=quoted.Match(text,m.Index);
            if(!result.Success)continue;
            var g=result.Groups[1];
            if(key!=DisplayKey&&!Regex.IsMatch(g.Value,@"^[0-9]+(?:\.[0-9]+)?$"))continue;
            try{Normalize(key,g.Value);positions.Add(key,g);}catch(InvalidDataException){}
        }
    }
    static string Normalize(string key,string input)=>key==DisplayKey?DisplayValue(input):Fields.Single(x=>x.Key==key).Parse(input);
    static byte[] Read(string file){
        var info=new FileInfo(file);
        if(!info.Exists || info.Length>1024*1024 || info.LinkTarget!=null || info.Directory?.LinkTarget!=null)
            throw new IOException("Missing, linked or oversized config_mp.cfg.");
        return File.ReadAllBytes(file);
    }
    internal byte[] Render(IReadOnlyDictionary<string,string> updates,IReadOnlyDictionary<string,string>? remap=null){
        var buffer=new StringBuilder(Encoding.Latin1.GetString(source));
        var replacements=new List<(Group Match,string Text)>();
        if(remap!=null){
            var used=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            if(remap.Keys.Any(k=>!Bindings.ContainsKey(k)))throw new InvalidDataException("Unknown binding.");
            foreach(var pair in keyTokens){
                string key=remap.GetValueOrDefault(pair.Key,pair.Key);
                if(!Available.Contains(key)||!used.Add(key))throw new InvalidDataException("Key unavailable or assigned twice.");
                if(key!=pair.Key)replacements.Add((pair.Value,key));
            }
        }
        if(updates.Keys.Any(k=>!positions.ContainsKey(k)))throw new InvalidDataException("Unrecognized or ambiguous setting.");
        foreach(var item in updates.OrderByDescending(x=>positions[x.Key].Index)){
            string value=Normalize(item.Key,item.Value);
            var match=positions[item.Key];
            if(value!=Normalize(item.Key,match.Value))replacements.Add((match,value));
        }
        foreach(var (match,value) in replacements.OrderByDescending(v=>v.Match.Index))
            buffer.Remove(match.Index,match.Length).Insert(match.Index,value);
        return Encoding.Latin1.GetBytes(buffer.ToString());
    }
    string Structure(){
        var buffer=new StringBuilder(Encoding.Latin1.GetString(source));
        foreach(var g in positions.Values.Concat(keyTokens.Values).OrderByDescending(g=>g.Index))
            buffer.Remove(g.Index,g.Length).Insert(g.Index,'\0');
        return buffer.ToString();
    }
    static string Digest(byte[] data)=>Convert.ToHexString(SHA256.HashData(data));
    string Backup=>path+".mw2control.bak";
    string Marker=>path+".mw2control.sha256";
    public bool HasUndo=>File.Exists(Backup)&&File.Exists(Marker);
    public void Undo(Func<bool> ready){
        var bytes=Read(Backup);
        if(Encoding.ASCII.GetString(Read(Marker))!=Digest(source)+" "+Digest(bytes))
            throw new IOException("The game config or backup changed. An automatic undo would overwrite newer edits.");
        var old=new GameOptions(Backup);
        if(old.Structure()!=Structure())
            throw new InvalidDataException("The backup differs outside editable settings.");
        Write(bytes,ready);
    }
    public void Apply(IReadOnlyDictionary<string,string> changes,Func<bool> ready,IReadOnlyDictionary<string,string>? remap=null)=>Write(Render(changes,remap),ready);
    void Write(byte[] next,Func<bool> ready){
        if(next.SequenceEqual(source))return;
        if(!ready() || !Read(path).SequenceEqual(source))throw new IOException("Close MW2 and reload the current settings before saving.");
        string temp=path+"."+Guid.NewGuid().ToString("N")+".tmp";
        if(File.Exists(Backup)&&!File.Exists(Marker))throw new IOException("Preserve or rename the existing backup before continuing.");
        foreach(var file in new[]{Backup,Marker})if(new FileInfo(file).LinkTarget!=null)throw new IOException("Linked backups are unsupported.");
        try{
            using(var f=new FileStream(temp,FileMode.CreateNew,FileAccess.Write,FileShare.None)){
                f.Write(next);f.Flush(true);
            }
            if(!ready()||!Read(path).SequenceEqual(source))throw new IOException("The game or config changed. Reload and retry.");
            File.Replace(temp,path,Backup);
            if(!Read(Backup).SequenceEqual(source))throw new IOException("Concurrent edit detected. The other version is in the backup.");
            File.WriteAllText(Marker,Digest(next)+" "+Digest(source),Encoding.ASCII);
        } finally{if(File.Exists(temp))File.Delete(temp);}
    }
}
