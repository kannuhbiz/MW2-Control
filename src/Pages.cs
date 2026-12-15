using Microsoft.Win32;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Text.RegularExpressions;

namespace MW2Control;

internal sealed partial class Shell {
    internal string? SampleConfig;
    Action? saveOptions;
    bool optionsDirty;
    static string Short(string text)=>text.Length>13?text[..12]+"…":text;
    bool Ask(string message)=>MessageBox.Show(this,message,Title,MessageBoxButton.YesNo,MessageBoxImage.Question,
        MessageBoxResult.No)==MessageBoxResult.Yes;
    void Navigate(int page){
        if(tab==5 && optionsDirty && !Ask(T("Discard unsaved game settings?","Abandonner les modifications du jeu ?")))return;
        tab=page;Build();
    }
    string InstallStatus(){
        try {
            if(SampleConfig!=null)return T("Demo","Démo");
            return Game.Verified(Game.Executable)?T("Verified","Vérifié"):
                File.Exists(Game.Executable)?T("Unknown build","Version inconnue"):T("Not found","Introuvable");
        }catch(IOException){return T("Busy","Occupé");}
    }
    void ChooseGame(bool manual){
        string path="";
        if(manual){
            var picker=new OpenFileDialog{Title=T("Choose MW2 Multiplayer","Sélectionnez MW2 multijoueur"),
                Filter="MW2 Multiplayer|iw4mp.exe",CheckFileExists=true,FileName="iw4mp.exe"};
            if(picker.ShowDialog(this)!=true)return;
            path=picker.FileName;
        }
        if(!Game.Verified(SteamInstall.Resolve(path)))throw new InvalidDataException(T("Choose the supported Steam build of iw4mp.exe.","Choisissez une version Steam compatible d’iw4mp.exe."));
        draft.GamePath=path;Commit();Build();
    }
    void MatchHz(){
        var m=Regex.Match(Game.Display(),@"(\d{2,3})\s*Hz",RegexOptions.IgnoreCase);
        if(!m.Success || !int.TryParse(m.Groups[1].Value,out int rate)||rate<60||rate>500)
            throw new InvalidDataException(T("Choose an FPS cap manually. MW2 has no supported refresh rate saved.","Choisissez la limite manuellement. Fréquence non disponible."));
        draft.Selected.Values["com_maxfps"]=rate;dirty=true;Build();
    }
    FrameworkElement KeyEditor(GameOptions config,Dictionary<string,string> remap,Action update){
        var list=new UniformGrid{Columns=2};
        var buttons=new Dictionary<string,Button>();
        void Refresh(){
            foreach(var (key,b) in buttons){
                b.Content=remap.GetValueOrDefault(key,key)+"  ▾";
                b.Foreground=remap.ContainsKey(key)?gold:ink;
            }
            update();
        }
        void Assign(string src,string key){
            string prev=remap.GetValueOrDefault(src,src);
            string? taken=config.Bindings.Keys.FirstOrDefault(k=>remap.GetValueOrDefault(k,k)==key);
            void Set(string a,string b){if(a==b)remap.Remove(a);else remap[a]=b;}
            if(taken!=null)Set(taken,prev);
            Set(src,key);Refresh();
        }
        foreach(var (key,action) in config.Bindings){
            string label=GameOptions.Actions[action].Split('|')[draft.French?1:0];
            var b=Btn("",()=>{});b.MinWidth=94;b.Padding=new(8,4,8,4);b.MinHeight=30;
            AutomationProperties.SetName(b,label+" • "+key);
            b.Click+=(_,_)=>{
                var ctx=new ContextMenu{PlacementTarget=b,Placement=PlacementMode.Bottom};
                foreach(var section in config.Available.GroupBy(s=>s.Length==1?T("Letters & digits","Lettres et chiffres"):
                           s.StartsWith("M")?T("Mouse","Souris"):T("Other keys","Autres touches"))){
                    var submenu=new MenuItem{Header=section.Key};
                    foreach(string choice in section){
                        var occupied=config.Bindings.FirstOrDefault(kv=>remap.GetValueOrDefault(kv.Key,kv.Key)==choice);
                        string suffix=occupied.Key==null?"":"    ·    "+GameOptions.Actions[occupied.Value].Split('|')[draft.French?1:0];
                        var it=new MenuItem{Header=choice+suffix,IsChecked=choice==remap.GetValueOrDefault(key,key)};
                        it.Click+=(_,_)=>Assign(key,choice);
                        submenu.Items.Add(it);
                    }
                    ctx.Items.Add(submenu);
                }
                ctx.IsOpen=true;
            };
            buttons[key]=b;
            var row=Box(Split(1,Txt(label,13,ink,true),b),panel,8,7);row.Margin=M(0,0,7,6);list.Children.Add(row);
        }
        Refresh();
        var explain=Txt(T("Using an assigned key swaps the two actions. Custom commands and reserved keys stay untouched.",
            "Une touche occupée échange les deux actions. Les commandes personnalisées restent intactes."),12.5,mute,false,M(0,9,0,10));
        var fold=new Expander{Foreground=ink,FontWeight=FontWeights.SemiBold,Margin=M(0,8,0,6),
            Header=T("Keyboard & mouse bindings","Touches et souris")+"   ·   "+buttons.Count,
            Content=Join(false,explain,list)};
        return fold;
    }
    FrameworkElement ProfilePage(){
        var name=Field();name.MaxLength=24;
        AutomationProperties.SetName(name,T("New profile name","Nom du profil"));
        var active=Profiles[draft.Active];
        var title=Txt(T("Make a copy of ","Copier ")+active,17,ink,true,M(0,0,0,6));
        var help=Txt(T("Give your copy a name. You can keep up to eight custom profiles.",
            "Nommez la copie. Vous pouvez garder huit profils personnalisés."),13,mute,false,M(0,0,0,13));
        var create=Btn(T("Duplicate","Dupliquer"),()=>{
            if(Profiles.Any(n=>n.Equals(name.Text.Trim(),StringComparison.OrdinalIgnoreCase)))
                throw new InvalidDataException(T("Choose a unique name.","Choisissez un nom unique."));
            draft.Duplicate(name.Text);dirty=true;Build();
        },true);
        var rows=Join(false,Box(Join(false,title,help,Split(1,name,create,10)),panel),
            Txt(T("Saved profiles","Profils enregistrés"),15,ink,true,M(0,15,0,9)));
        for(int i=0;i<draft.Profiles.Length;i++){
            int idx=i;
            var p=draft.Profiles[i];
            string summary=p.Get("com_maxfps","—")+" FPS    ·    "+p.Get("cg_fov","—")+"°    ·    "+p.Values.Count+T(" changes"," réglages");
            var tools=Stack(true);
            if(i>=4){
                var remove=Btn(T("Remove","Retirer"),()=>{
                    if(!Ask(T("Remove this custom profile?","Supprimer ce profil ?")))return;
                    var prev=draft.Active;draft.Active=idx;draft.RemoveCustom();
                    if(prev!=idx)draft.Active=prev>idx?prev-1:prev;
                    dirty=true;Build();
                });remove.Margin=M(0,0,8);tools.Children.Add(remove);
            }
            tools.Children.Add(Btn(i==draft.Active?T("Selected","Sélectionné"):T("Select","Choisir"),
                ()=>{draft.Active=idx;dirty=true;Build();},false,i==draft.Active));
            var card=Box(Split(1,Join(false,Txt(Profiles[i],14,i==draft.Active?gold:ink,true),Txt(summary,12,mute)),tools,8),panel,10);
            card.Margin=M(0,0,0,6);rows.Children.Add(card);
        }
        rows.Children.Add(Txt(T("Profiles contain display overrides only. Game settings have a separate save and undo.",
            "Les profils contiennent les réglages d’affichage. Les options du jeu sont enregistrées séparément."),12.5,mute));
        return rows;
    }
    FrameworkElement ModePicker(string? original,Dictionary<string,string> changes,Action update){
        var caption=Txt(T("Display mode","Mode d’affichage"),15,ink,true);
        if(original==null){
            var missing=Box(Join(false,caption,Txt(T("A unique supported display mode was not found. Save the graphics options in MW2 first.",
                "Mode d’affichage non reconnu. Enregistrez les options graphiques dans MW2."),12,mute,false,M(0,4))),panel,13);
            missing.Margin=M(0,0,7,10);
            return missing;
        }
        string saved=GameOptions.DisplayValue(original);
        var group=new UniformGrid{Rows=1,Columns=3,VerticalAlignment=VerticalAlignment.Center};
        var buttons=new Dictionary<string,Button>();
        void SelectMode(string value){
            if(value==saved)changes.Remove(GameOptions.DisplayKey);else changes[GameOptions.DisplayKey]=value;
            foreach(var (key,b) in buttons){
                bool selected=key==value;
                b.Background=selected?accent:flat;
                b.Foreground=selected?Hex("1B1913"):ink;
                AutomationProperties.SetItemStatus(b,selected?T("Selected","Sélectionné"):"");
            }
            update();
        }
        foreach(var mode in GameOptions.DisplayModes){
            var button=Btn(T(mode.En,mode.Fr),()=>SelectMode(mode.Value));
            button.Padding=new(8,8,8,8);button.Margin=M(4);
            button.ToolTip=mode.Value=="windowed (no border)"?
                T("Uses MW2’s native borderless window. Match your desktop resolution in MW2 to fill the screen.",
                  "Utilise le mode sans bordure de MW2. Utilisez la résolution du bureau pour remplir l’écran."):T(mode.En,mode.Fr);
            AutomationProperties.SetAutomationId(button,"display-"+mode.En);
            buttons.Add(mode.Value,button);
            group.Children.Add(button);
        }
        SelectMode(saved);
        var hint=Txt(T("Applies at next launch. Keeps resolution.","Au prochain lancement. Résolution conservée."),12,mute,false,M(0,3));
        var box=Box(Split(.41,Join(false,caption,hint),group,8),panel,13);
        box.Margin=M(0,0,7,11);
        return box;
    }
    FrameworkElement OptionPage(DockPanel dock){
        optionsDirty=false;saveOptions=null;
        GameOptions config;
        try{
            if(SampleConfig==null&&!Game.Verified(Game.Executable))throw new InvalidDataException();
            config=new GameOptions(SampleConfig??Game.ConfigPath);
            if(config.Values.Count==0)throw new InvalidDataException();
        }catch(Exception e) when(e is IOException or InvalidDataException or UnauthorizedAccessException){
            return Box(Join(false,Txt(T("Game settings unavailable","Options indisponibles"),17,ink,true),
                Txt(T("Choose the supported iw4mp.exe in Settings. Launch Multiplayer once to create config_mp.cfg, then close the game and reload.",
                      "Sélectionnez iw4mp.exe dans Préférences. Lancez le jeu une fois puis fermez-le et rechargez."),14,mute,false,M(0,9,0,15)),
                Btn(T("Open settings","Préférences"),()=>Navigate(4))),panel);
        }
        var changes=new Dictionary<string,string>();
        var remap=new Dictionary<string,string>();
        var original=config.Values;
        var group=new UniformGrid{Columns=2,Margin=M(0,0,-7)};
        var summary=Txt("",13,mute,false,M(0,8,0,10));
        bool Ready()=>SampleConfig==null && Game.Running().Length==0 && Game.Verified(Game.Executable);
        void Update(){
            optionsDirty=changes.Count+remap.Count>0;
            summary.Text=optionsDirty?(changes.Count+remap.Count)+T(" pending changes. Preview before saving."," modifications en attente. Vérifiez avant de sauvegarder."):
                T("No changes. The last save can be undone while the file is unchanged.","Aucun changement. La dernière sauvegarde peut être annulée.");
            summary.Foreground=optionsDirty?gold:mute;
        }
        var picker=ModePicker(original.GetValueOrDefault(GameOptions.DisplayKey),changes,Update);
        foreach(var d in GameOptions.Fields){
            if(!original.TryGetValue(d.Key,out string? raw))continue;
            string label=T(d.En,d.Fr);
            string before=d.Parse(raw);
            void Change(string s){
                if(s==before)changes.Remove(d.Key);else changes[d.Key]=s;
                Update();
            }
            FrameworkElement edit;
            if(d.Switch){
                bool v=before=="1";
                var btn=Btn("",()=>{});btn.Padding=new(8,4,8,4);btn.MinHeight=30;
                void Paint(){btn.Content=v?T("On","Oui"):T("Off","Non");btn.Foreground=v?gold:mute;}
                Paint();btn.Click+=(_,_)=>{v=!v;Paint();Change(v?"1":"0");};
                edit=btn;
            }else{
                var value=Field(before);value.Padding=new(6,2,6,2);value.MinHeight=30;
                value.TextAlignment=TextAlignment.Center;value.MaxLength=10;
                value.TextChanged+=(_,_)=>{
                    try{Change(d.Parse(value.Text));value.BorderBrush=line;}
                    catch(InvalidDataException){Change(value.Text);value.BorderBrush=Hex("F76A68");}
                };
                edit=value;
            }
            edit.Width=79;AutomationProperties.SetName(edit,label);
            var card=Box(Split(1,Txt(label,13,ink,true),edit,5),panel,8,7);
            card.ToolTip=$"{d.Key}    {d.Min} – {d.Max}";card.Margin=M(0,0,7,6);
            group.Children.Add(card);
        }
        Update();
        void RequireClosed(){
            if(!Ready())throw new IOException(T("Close MW2 and verify its location before saving.","Fermez MW2 et vérifiez son emplacement."));
        }
        saveOptions=()=>{
            if(!optionsDirty)return;
            RequireClosed();
            string preview=string.Join(Environment.NewLine,GameOptions.Fields.Where(d=>changes.ContainsKey(d.Key))
                .Select(d=>T(d.En,d.Fr)+"    "+original[d.Key]+" → "+d.Parse(changes[d.Key]))
                .Concat(remap.Select(k=>GameOptions.Actions[config.Bindings[k.Key]].Split('|')[draft.French?1:0]+"    "+k.Key+" → "+k.Value)));
            if(changes.TryGetValue(GameOptions.DisplayKey,out var mode)){
                string Label(string raw){
                    var choice=GameOptions.DisplayModes.Single(m=>m.Value==GameOptions.DisplayValue(raw));
                    return T(choice.En,choice.Fr);
                }
                preview=T("Display mode","Mode d’affichage")+"    "+Label(original[GameOptions.DisplayKey])+" → "+Label(mode)
                    +(preview.Length>0?Environment.NewLine+preview:"");
            }
            if(Ask(T("Save these values to config_mp.cfg? A local undo copy will be created.","Enregistrer dans config_mp.cfg avec sauvegarde locale ?")+"\n\n"+preview)){
                config.Apply(changes,Ready,remap);store.Record("Game settings saved • "+(changes.Count+remap.Count));Build();
            }
        };
        var undo=Btn(T("Undo last save","Annuler la sauvegarde"),()=>{
            RequireClosed();
            if(!Ask(T("Restore the previous config and discard pending edits?","Rétablir la configuration précédente ?")))return;
            config.Undo(Ready);store.Record("Game settings restored");Build();
        });
        undo.IsEnabled=config.HasUndo;undo.Opacity=config.HasUndo?1:.45;
        var reload=Btn(T("Reload","Actualiser"),()=>Navigate(5));reload.Margin=M(8);
        var bar=Join(false,summary,Split(1,Join(true,undo,reload),Btn(T("Preview & save","Vérifier et enregistrer"),saveOptions,true)));
        DockPanel.SetDock(bar,Dock.Bottom);dock.Children.Add(bar);
        return Join(false,picker,group,KeyEditor(config,remap,Update));
    }
}
