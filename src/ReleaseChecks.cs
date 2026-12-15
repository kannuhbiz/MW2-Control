using System.Text;
namespace MW2Control;
internal static class ReleaseChecks {
    public static string Config="";
    public static void Run(Storage test,Action<bool,string> check){
        static void Reject(Action task){
            try{task();}
            catch(Exception ex) when(ex is InvalidDataException or IOException or ArgumentException or System.Text.Json.JsonException){return;}
            throw new Exception("An invalid operation was accepted");
        }
        var prefs=new Preferences();
        check(!prefs.Enabled&&!prefs.Confirmed,"new users opt into runtime changes");
        prefs.Duplicate("Trial 250");prefs.Selected.Values["com_maxfps"]=250;
        check(prefs.Profiles[0].Values["com_maxfps"]==240,"custom preset copies independent values");
        Reject(()=>prefs.Duplicate("Trial 250"));Reject(()=>prefs.Duplicate("../bad"));
        for(int i=1;i<8;i++)prefs.Duplicate("Personal "+i);
        Reject(()=>prefs.Duplicate("Overflow"));
        test.Save(prefs);
        check(test.Load().Profiles.Length==12,"custom names, slot bounds, persistence");
        prefs.RemoveCustom();check(prefs.Active==0&&prefs.Profiles.Length==11,"custom profile removal");
        string home=Path.GetDirectoryName(test.Config)!;
        string exported=Path.Combine(home,"example.json");
        Storage.Export(exported,prefs.Profiles[4]);
        var imported=Storage.Read<Profile>(exported);imported.Validate();
        check(imported.Get("com_maxfps")=="250"&&!File.ReadAllText(exported).Contains("GamePath"),"share only a profile");
        File.WriteAllText(exported,"{\"Enabled\":true,\"Values\":{}}");
        Reject(()=>Storage.Read<Profile>(exported));
        File.WriteAllText(exported,"{\"Values\":{\"r_fog\":4}}");
        Reject(()=>Storage.Read<Profile>(exported).Validate());
        File.WriteAllText(exported,new string('a',70000));
        Reject(()=>Storage.Read<Profile>(exported));
        check(true,"reject invalid, oversized or privileged imports");
        string steam=Path.Combine(home,"Steam");
        string second=Path.Combine(home,"Other library");
        string apps=Path.Combine(second,"steamapps");
        string folder=Path.Combine(apps,"common","Example MW2");
        Directory.CreateDirectory(Path.Combine(steam,"steamapps"));Directory.CreateDirectory(folder);
        File.WriteAllText(Path.Combine(steam,"steamapps","libraryfolders.vdf"),"\"libraryfolders\"\n{\n \"1\"\n {\n  \"path\"  \""+second.Replace(@"\",@"\\")+"\"\n }\n}");
        File.WriteAllText(Path.Combine(apps,"appmanifest_10190.acf"),"\"AppState\"\n{\n \"installdir\" \"Example MW2\"\n}");
        string game=Path.Combine(folder,"iw4mp.exe");File.WriteAllText(game,"TEST");
        check(SteamInstall.Detect([steam])==game&&!Game.Verified(game),"alternate Steam library found, wrong binary rejected");
        check(!SteamInstall.IsLocalGame(@"\\remote\game\iw4mp.exe")&&!SteamInstall.IsLocalGame("iw4mp.exe"),"reject remote or relative game paths");
        Config=Path.Combine(folder,"config_mp.cfg");
        const string source="// sample\r\nbind F1 \"example\"\n// UTF-8 • café\r\nseta sensitivity \"5.000\" // preserve\r\nseta snd_volume \"0.8\"\r\nseta m_filter \"0\"\nseta r_vsync \"0\"\nseta CG_chatHeight \"4\"\r\nseta cg_chatHeight \"8\"\nseta unknown \"99\"";
        var bytes=Encoding.UTF8.GetBytes(source);
        File.WriteAllBytes(Config,bytes);
        var options=new GameOptions(Config);
        check(options.Values.Count==4&&!options.Values.ContainsKey("cg_chatHeight"),"ignore unknown and duplicate game keys");
        var changes=new Dictionary<string,string>{{"sensitivity","6,25"},{"snd_volume","0.3"}};
        Reject(()=>options.Apply(changes,()=>false));
        Reject(()=>options.Render(new Dictionary<string,string>{{"sensitivity","7;command"}}));
        Reject(()=>options.Render(new Dictionary<string,string>{{"unknown","0"}}));
        Reject(()=>options.Render(new Dictionary<string,string>{{"r_vsync","2"}}));
        check(File.ReadAllBytes(Config).SequenceEqual(bytes),"running-game and invalid writes refused");
        options.Apply(changes,()=>true);
        check(File.ReadAllText(Config)==source.Replace("5.000","6.25").Replace("0.8","0.3"),"preserve comments, binds, non-ASCII bytes and line endings");
        Reject(()=>options.Apply(changes,()=>true));
        var changed=new GameOptions(Config);changed.Undo(()=>true);
        check(File.ReadAllBytes(Config).SequenceEqual(bytes),"byte-for-byte undo");
        File.AppendAllText(Config,"\n// external edit");
        Reject(()=>new GameOptions(Config).Undo(()=>true));
        check(true,"protect external edits during save and undo");
        const string binds="bind A \"+moveleft\"\r\nbind SHIFT \"+breath_sprint\"\r\nbind ESCAPE \"togglemenu\"\r\nbind X \"say hello; command\"\r\nseta sensitivity \"4.0\"\r\n";
        File.WriteAllText(Config,binds);
        var controls=new GameOptions(Config);
        check(controls.Bindings.Count==2&&!controls.Available.Contains("X"),"custom bindings protected");
        Reject(()=>controls.Render(new Dictionary<string,string>(),new Dictionary<string,string>{{"A","X"}}));
        Reject(()=>controls.Render(new Dictionary<string,string>(),new Dictionary<string,string>{{"A","SHIFT"}}));
        Reject(()=>controls.Render(new Dictionary<string,string>(),new Dictionary<string,string>{{"A","K\nbind x"}}));
        var keys=new Dictionary<string,string>{{"A","SHIFT"},{"SHIFT","A"}};
        controls.Apply(new Dictionary<string,string>{{"sensitivity","3.5"}},()=>true,keys);
        string text=File.ReadAllText(Config);
        check(text.Contains("bind SHIFT \"+moveleft\"")&&text.Contains("bind A \"+breath_sprint\"")&&text.Contains("say hello; command"),"mixed edits and key swap");
        new GameOptions(Config).Undo(()=>true);
        check(File.ReadAllText(Config)==binds,"restore mixed key and numeric edits");
        Config=Path.Combine(home,"demo.cfg");
        var sample=new[]{"5","0","0","0.8","0.5","1","4","12000","4","5","1","1","0","1","0.8","1"};
        File.WriteAllLines(Config,GameOptions.Fields.Select((d,i)=>"seta "+d.Key+" \""+sample[i]+"\""));
        File.AppendAllText(Config,"bind A \"+moveleft\"\r\nbind D \"+moveright\"\r\nbind W \"+forward\"\r\nbind S \"+back\"\r\n");
        check(new GameOptions(Config).Values.Count==16,"all expected player options");
        check(Catalogue.Controls.Count==29&&Catalogue.Controls.Values.All(d=>Catalogue.Reference.ContainsKey(d.Name)), "reference coverage of 29 live settings");
    }
}
