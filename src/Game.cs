using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace MW2Control;

internal static class Game {
    public static string Executable {get; private set;}="";
    public static void Find(string chosen="") => Executable=SteamInstall.Resolve(chosen);
    public static string ConfigPath=>Path.Combine(Path.GetDirectoryName(Executable)??"","players","config_mp.cfg");
    public const string Hash="926F8A47959F2B24420898D07F599883E0866050D42D5289F94EEF546A4A3492";
    public static bool Verified(string path) {
        if(!SteamInstall.IsLocalGame(path)||!File.Exists(path))return false;
        using var file=File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(file))==Hash;
    }
    public static string Display() {
        try {
            if(Executable.Length==0)return "MW2   /   2009";
            var lines=File.ReadAllLines(ConfigPath);
            string Get(string k)=>lines.First(l=>l.StartsWith("seta "+k+" ",StringComparison.OrdinalIgnoreCase)).Split('"')[1];
            return Get("r_mode").Replace("x"," × ")+"   /   "+Get("r_displayRefresh");
        }catch{return "MW2   /   2009";}
    }
    public static void Launch()=>Process.Start(new ProcessStartInfo("steam://rungameid/10190"){UseShellExecute=true});
    public static bool OtherController(){
        foreach(var name in new[]{"MW2.FPS.Unlocker","mw2-fps-unlocker","Lindra Market v3","Lindra Market","Market"}){
            var found=Process.GetProcessesByName(name);
            foreach(var proc in found)proc.Dispose();
            if(found.Length>0)return true;
        }
        return false;
    }
    public static int[] Running(){
        var running=Process.GetProcessesByName("iw4mp");
        try{return running.Select(p=>p.Id).ToArray();}
        finally{foreach(var proc in running)proc.Dispose();}
    }
}

internal interface IDisplay : IDisposable {
    bool Alive {get;}
    int? Read(Setting d);
    bool Change(Setting d,int expected,int value);
}

// Fixed build, exact Steam path, typed local display variables only. No editable addresses,
// remote commands, executable patches, debug rights, or alterations to game files.
internal sealed partial class Iw4Display : IDisplay {
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern SafeProcessHandle OpenProcess(uint access,bool inherit,int pid);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool ReadProcessMemory(SafeProcessHandle handle,nint src,[Out] byte[] buffer,nuint size,out nuint bytes);
    [DllImport("kernel32.dll",SetLastError=true)]
    static extern bool WriteProcessMemory(SafeProcessHandle handle,nint dst,byte[] bytes,nuint size,out nuint written);
    [DllImport("kernel32.dll")]
    static extern bool GetExitCodeProcess(SafeProcessHandle handle,out uint code);
    readonly Process game;
    readonly bool readOnly;
    readonly SafeProcessHandle handle;
    readonly long image;
    readonly int size;
    readonly Dictionary<string,long> bound=new();
    public bool Alive=>!handle.IsInvalid && !handle.IsClosed && GetExitCodeProcess(handle,out var c) && c==259;
    public Iw4Display(int id,bool readOnly=false){
        this.readOnly=readOnly;
        game=Process.GetProcessById(id);
        try{
            var module=game.MainModule??throw new InvalidOperationException();
            if(!String.Equals(module.FileName,Game.Executable,StringComparison.OrdinalIgnoreCase)||
                !Game.Verified(module.FileName))throw new InvalidDataException("Unsupported MW2 location or build");
            image=module.BaseAddress.ToInt64();
            size=module.ModuleMemorySize;
            handle=OpenProcess(readOnly?0x1010u:0x1038u,false,id);
            if(handle.IsInvalid||game.HasExited || !Alive){
                handle.Dispose();throw new UnauthorizedAccessException();
            }
        }catch{game.Dispose();throw;}
    }
    byte[]? Bytes(long address,int length){
        if(address<image || address>image+size-length)return null;
        var bytes=new byte[length];
        return ReadProcessMemory(handle,(nint)address,bytes,(nuint)length,out var n) && n==(nuint)length?bytes:null;
    }
    // Validate identity and type on each lookup, even after a map change.
    (long Address,int Bits)? Locate(Setting d){
        if(!Catalogue.Controls.TryGetValue(d.Name,out var supported)||!ReferenceEquals(supported,d)||!Alive)return null;
        var slot=Bytes(image+d.Slot,8);
        if(slot==null)return null;
        long ptr=BitConverter.ToInt64(slot);
        long start=image+0x66b1f70;
        if(ptr<start || ptr>=start+4096*96 || (ptr-start)%96!=0)return null;
        var data=Bytes(ptr,20);
        if(data==null||data[12]!=(byte)d.Kind)return null;
        var name=Bytes(BitConverter.ToInt64(data),d.Name.Length+1);
        if(name==null || name[^1]!=0 || !String.Equals(Encoding.ASCII.GetString(name,0,name.Length-1),d.Name,StringComparison.OrdinalIgnoreCase)) return null;
        int bits=d.Width==1?data[16]:BitConverter.ToInt32(data,16);
        if(!double.IsFinite(d.Unpack(bits)) || (d.Width==1 && bits>1))return null;
        return (ptr+16,bits);
    }
    public int? Read(Setting d){
        var x=Locate(d);
        if(!x.HasValue)return null;
        if(bound.TryGetValue(d.Name,out var a)&&a!=x.Value.Address)return null;
        bound[d.Name]=x.Value.Address;return x.Value.Bits;
    }
    public bool Change(Setting d,int expected,int value){
        if(readOnly||Profile.OverlayKey(d.Name))return false;
        var x=Locate(d);
        if(!x.HasValue || x.Value.Bits!=expected || !bound.TryGetValue(d.Name,out var boundAt) || x.Value.Address!=boundAt)return false;
        var bytes=BitConverter.GetBytes(value);
        return WriteProcessMemory(handle,(nint)boundAt,bytes,(nuint)d.Width,out var n)&& n==(nuint)d.Width;
    }
    public void Dispose(){handle.Dispose();game.Dispose();}
}

internal sealed class Session(IDisplay display) : IDisposable {
    public bool Alive=>display.Alive;
    readonly Dictionary<Setting,int> original=new(),owned=new();
    public Dictionary<string,string> Observed {get;}=new();
    public int Writes {get;private set;}
    public int Matched {get;private set;}
    public int Pending {get;private set;}
    public bool Apply(Profile p) {
        p.Validate();
        var skipped=0;
        Matched=Pending=0;
        Observed.Clear();
        bool wantsPing=p.Values.ContainsKey(Profile.Graph);
        bool pingReady=!wantsPing || (display.Read(Catalogue.Controls[Profile.Graph])!=null && display.Read(Catalogue.Controls[Profile.Text])!=null);
        foreach(var d in Catalogue.All.OrderBy(d=>(d.Name is Profile.Graph or Profile.Text)&&p.Values.GetValueOrDefault(d.Name)==1?-1:0)){
            if(Profile.OverlayKey(d.Name))continue;
            if(!pingReady && d.Name is Profile.Graph or Profile.Text){skipped++;continue;}
            bool on=p.Values.TryGetValue(d.Name,out var v);
            var now=display.Read(d);
            if(!now.HasValue){
                if(on || owned.ContainsKey(d))skipped++;
                continue;
            }
            int current=now.Value;
            Observed[d.Name]=d.Format(d.Unpack(current));
            if(!on){
                if(owned.TryGetValue(d,out var last)){
                    // Do not undo a change the game or user made independently.
                    if(current==last && current!=original[d]){
                        if(!display.Change(d,current,original[d])||display.Read(d)!=original[d]){skipped++; continue;}
                        Writes++;Observed[d.Name]=d.Format(d.Unpack(original[d]));
                    }
                    owned.Remove(d);
                }
                original.Remove(d);
                continue;
            }
            int goal=d.Pack(v);
            if(current!=goal){
                if(!d.Valid(d.Unpack(current)) && !(d.Name=="com_maxfps"&&current==0)){
                    skipped++;continue;
                }
                original.TryAdd(d,current);
                if(!display.Change(d,current,goal)){
                    if(d.Name is Profile.Graph or Profile.Text)pingReady=false;
                    skipped++;continue;
                }
                owned[d]=goal;Writes++;
                if(display.Read(d)!=goal){
                    if(d.Name is Profile.Graph or Profile.Text)pingReady=false;
                    skipped++;continue;
                }
                Observed[d.Name]=d.Format(d.Unpack(goal));
            }
            Matched++;
        }
        Pending=skipped;
        return skipped==0;
    }
    public void Dispose()=>display.Dispose();
}

internal enum Phase { Off,Waiting,Conflict,Ambiguous,Unsupported,Access,Loading,Partial,Applied,Default }
internal sealed class Monitor : IDisposable {
    readonly Storage store;
    readonly Func<int[]> running;
    readonly Func<int,IDisplay> open;
    readonly Func<bool> conflict;
    int id;
    Session? session;
    DateTime retry,connected;
    public Phase State {get;private set;}=Phase.Off;
    public int AttachedPid=>session?.Alive==true ? id : 0;
    public string Verification {get;private set;}="";
    public Dictionary<string,string> Observed=>session?.Observed??new();
    public Monitor(Storage log,Func<int[]>? processes=null,Func<int,IDisplay>? attach=null,Func<bool>? other=null){
        store=log;running=processes??Game.Running;open=attach??(pid=>new Iw4Display(pid));conflict=other??Game.OtherController;
    }
    void Show(Phase phase,string verification=""){
        if(State!=phase || Verification!=verification)store.Record(phase+" "+verification);
        State=phase;Verification=verification;
    }
    public void Tick(Preferences prefs){
        try{
            if(!prefs.Confirmed||!prefs.Enabled){Release();Show(Phase.Off);return;}
            if(prefs.Selected.Values.Count==0){Release();Show(Phase.Default);return;}
            int[] candidates=running();
            if(candidates.Length!=1){
                Release();Show(candidates.Length==0?Phase.Waiting:Phase.Ambiguous);return;
            }
            if(conflict()){Release(false);Show(Phase.Conflict);return;}
            if(session!=null && (!session.Alive||id!=candidates[0]))Release(false);
            if(session==null){
                if(id==candidates[0]&&DateTime.UtcNow<retry)return;
                id=candidates[0];
                retry=DateTime.UtcNow.AddSeconds(12);
                session=new(open(id));
                connected=DateTime.UtcNow;
            }
            var p=prefs.Selected;
            bool ok=session.Apply(p);
            string result=$"{session.Matched} / {p.NativeCount}";
            Show(ok?(p.Values.Count==0?Phase.Default:Phase.Applied):
                ((DateTime.UtcNow-connected).TotalSeconds<15?Phase.Loading:Phase.Partial),result);
        } catch(InvalidDataException){Show(Phase.Unsupported);}
          catch(Exception ex) when(ex is System.ComponentModel.Win32Exception or IOException or InvalidOperationException or ArgumentException or UnauthorizedAccessException) {Show(Phase.Access);}
    }
    public void Release(bool restore=true){
        if(session!=null){
            try{
                if(restore&&session.Alive&&!conflict()&&!session.Apply(new Profile()))store.Record("Some settings could not be restored. Reopen MW2 to reset the session.");
            }finally{session.Dispose();session=null;}
        }
        id=0;
    }
    public void Dispose()=>Release();
}
