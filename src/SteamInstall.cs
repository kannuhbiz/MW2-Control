using Microsoft.Win32;
using System.Text.RegularExpressions;

namespace MW2Control;

internal static class SteamInstall {
    const string MainFolder="Call of Duty Modern Warfare 2";
    public static bool IsLocalGame(string path){
        if(string.IsNullOrWhiteSpace(path)||!Regex.IsMatch(path,@"^[A-Za-z]:[\\/]")||
           !Path.GetFileName(path).Equals("iw4mp.exe",StringComparison.OrdinalIgnoreCase))return false;
        try{return new DriveInfo(Path.GetPathRoot(path)!).DriveType is DriveType.Fixed or DriveType.Removable;}
        catch(Exception e) when(e is IOException or ArgumentException){return false;}
    }
    static string? ReadSmall(string file) {
        try {return new FileInfo(file) is {Exists:true,Length:<1048576}?File.ReadAllText(file):null;}
        catch(Exception e) when(e is IOException or UnauthorizedAccessException){return null;}
    }
    internal static IEnumerable<string> Libraries(string root) {
        yield return root;
        string config=ReadSmall(Path.Combine(root,"steamapps","libraryfolders.vdf"))??"";
        foreach(Match entry in Regex.Matches(config,"(?im)^\\s*\"(?:path|[0-9]+)\"\\s*\"([^\"\\r\\n]+)\"")){
            string path=entry.Groups[1].Value.Replace(@"\\",@"\");
            if(IsLocalGame(Path.Combine(path,"iw4mp.exe")))yield return path;
        }
    }
    internal static string Detect(IEnumerable<string> roots) {
        foreach(string folder in roots.Where(p=>!string.IsNullOrWhiteSpace(p))
                    .Where(p=>IsLocalGame(Path.Combine(p,"iw4mp.exe"))).SelectMany(Libraries).Distinct(StringComparer.OrdinalIgnoreCase)){
            string apps=Path.Combine(folder,"steamapps");
            string acf=ReadSmall(Path.Combine(apps,"appmanifest_10190.acf"))??"";
            var match=Regex.Match(acf,"(?im)^\\s*\"installdir\"\\s*\"([^\"\\r\\n]+)\"");
            string name=match.Success?match.Groups[1].Value:MainFolder;
            if(string.IsNullOrWhiteSpace(name) || name is "." or ".." || name.IndexOfAny(Path.GetInvalidFileNameChars())>=0)continue;
            string exe=Path.Combine(apps,"common",name,"iw4mp.exe");
            if(File.Exists(exe))return Path.GetFullPath(exe);
        }
        return "";
    }
    public static string Resolve(string manual=""){
        if(IsLocalGame(manual)&&File.Exists(manual))return Path.GetFullPath(manual);
        return Detect([
            Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam","SteamPath",null) as string??"",
            Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Valve\Steam","InstallPath",null) as string??"",
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86),"Steam")
        ]);
    }
}
