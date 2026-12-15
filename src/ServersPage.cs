using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Threading;

namespace MW2Control;

internal sealed partial class Shell {
    sealed record ServerTile(TextBlock State,TextBlock Mode,TextBlock Map,TextBlock Players,
        TextBlock Slots,UniformGrid Meter,Button Join);
    readonly Dictionary<string,ServerTile> serverTiles=new();
    DispatcherTimer? serverTimer;
    CancellationTokenSource? serverPage,serverRequest;
    Fleet? fleet;
    Button quick=null!,refresh=null!;
    TextBlock totals=null!,updated=null!,serverNotice=null!;
    long nextFetch;
    bool checkingJoin,failed;
    long messageUntil;
    internal Fleet? DemoFleet;

    bool ShowServers=>tab==9&&SampleConfig==null&&IsVisible&&WindowState!=WindowState.Minimized;

    void StopServers(){
        serverTimer?.Stop();serverTimer=null;
        serverPage?.Cancel();serverPage?.Dispose();serverPage=null;
        serverRequest?.Cancel();serverRequest=null;
        fleet=null;checkingJoin=false;failed=false;messageUntil=0;
    }
    void SyncServers(){
        if(!ShowServers){StopServers();return;}
        if(serverPage!=null)return;
        serverPage=new CancellationTokenSource();
        serverTimer=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(500)};
        serverTimer.Tick+=(_,_)=>{
            if(!ShowServers){StopServers();return;}
            if(serverRequest==null&&Environment.TickCount64>=nextFetch)_=ReadServers();
            else PaintServers();
        };
        serverTimer.Start();
        serverNotice.Text="";
        _=ReadServers();
    }
    // A join always gets its own fresh lookup. Selecting another tab cancels the handoff.
    async Task ReadServers(bool join=false,string? id=null){
        if(!ShowServers||serverPage==null||checkingJoin)return;
        if(serverRequest!=null&&!join)return;
        serverRequest?.Cancel();
        using var request=CancellationTokenSource.CreateLinkedTokenSource(serverPage.Token);
        serverRequest=request;checkingJoin=join;
        if(join)serverNotice.Text=T("Checking available seats…","Vérification des places…");
        PaintServers();
        try{
            var fresh=await ServerFeed.Fetch(request.Token);
            if(request.IsCancellationRequested||serverRequest!=request||!ShowServers)return;
            if(fleet!=null && fresh.Generated<fleet.Generated && Environment.TickCount64-fleet.Received<30000)
                throw new InvalidDataException();
            if(failed)serverNotice.Text="";
            fleet=fresh;failed=false;
            if(!join)return;
            var target=fresh.Target(id,Environment.TickCount64);
            if(target==null){
                serverNotice.Text=T("The lobby changed or filled. Choose another open server.","Le salon a changé ou est complet. Choisissez un autre serveur.");
                return;
            }
            try {
                if(ServerFeed.OpenSteam(target,uri=>Process.Start(new ProcessStartInfo(uri){UseShellExecute=true})))
                    serverNotice.Text=T("Sent to Steam. Check Steam or MW2 to finish joining.","Demande envoyée à Steam. Vérifiez Steam ou MW2.");
            }catch(Exception e) when(e is System.ComponentModel.Win32Exception or InvalidOperationException or FileNotFoundException){
                serverNotice.Text=T("Couldn’t open Steam. Start Steam and try again.","Impossible d’ouvrir Steam. Lancez Steam et réessayez.");
            }
        }catch(OperationCanceledException) when(request.IsCancellationRequested){}
        catch(Exception e) when(e is System.Net.Http.HttpRequestException or IOException or InvalidDataException or
                OperationCanceledException or System.Text.Json.JsonException or InvalidOperationException or FormatException){
            if(serverRequest!=request)return;
            failed=true;
            serverNotice.Text=T("No current server data. Retrying automatically…","Données indisponibles. Nouvelle tentative automatique…");
        }finally{
            if(serverRequest==request){
                if(join)messageUntil=Environment.TickCount64+8000;
                serverRequest=null;checkingJoin=false;
                nextFetch=Environment.TickCount64+4000;
                PaintServers();
            }
        }
    }

    static void Enable(Button b,bool on){b.IsEnabled=on;b.Opacity=on?1:.55;}
    void PaintServers(){
        if(tab!=9||serverTiles.Count!=5)return;
        long tick=Environment.TickCount64;
        var rows=failed?ServerFeed.Empty(LobbyState.Stale):fleet?.Current(tick)??ServerFeed.Empty(LobbyState.Waiting);
        var best=Fleet.Best(rows);
        Brush teal=Hex(light?"187553":"64DDA6");
        Brush blue=Hex(light?"246CA1":"7FC0FF");
        foreach(var r in rows){
            var tile=serverTiles[r.Id];
            string status=r.State switch{
                LobbyState.Offline=>T("Offline","Hors ligne"), LobbyState.Starting=>T("Starting","Démarrage"),
                LobbyState.Lobby=>T("In lobby","Dans le salon"), LobbyState.Loading=>T("Loading map","Chargement"),
                LobbyState.Changing=>T("Match over","Partie terminée"), LobbyState.Waiting=>T("Checking…","Vérification…"),
                LobbyState.Stale=>T("No signal","Indisponible"),LobbyState.Match when r.Full=>T("Lobby full","Complet"),
                LobbyState.Match when r.Direct=>T("Direct join","Accès direct"),
                LobbyState.Match=>T("In match","En partie"),_=>T("Updating…","Actualisation…")
            };
            tile.State.Text="●  "+status;
            tile.State.Foreground=r.Full?gold:r.Direct?blue:r.CanJoin?teal:mute;
            tile.Mode.Text=r.Mode.Length==0?"—":r.Mode;
            tile.Map.Text=r.Map.Length==0?"—":(r.State==LobbyState.Changing?T("Next · ","Suivante · "):"")+r.Map;
            tile.Players.Text=r.Players.HasValue?$"{r.Players} / {r.Capacity}":"—";
            tile.Slots.Text=r.Seats.HasValue?r.Seats+T(" open"," libres"):"";
            for(int i=0;i<tile.Meter.Children.Count;i++)
                ((Border)tile.Meter.Children[i]).Background=i<r.Players?(r.Full?gold:teal):line;
            tile.Join.Content=r.Full?T("Full","Complet"):T("Join  ↗","Rejoindre  ↗");
            Enable(tile.Join,r.CanJoin&&!checkingJoin);
            AutomationProperties.SetName(tile.Join,T("Join ","Rejoindre ")+r.Label);
        }
        int n=rows.Count(r=>r.Players.HasValue);
        int count=rows.Sum(r=>r.Players??0);
        totals.Text=n==0?T("Server status","État des serveurs"):
            $"{count} "+T(count==1?"player":"players",count==1?"joueur":"joueurs")+"   /   "+n+T(" of 5 reporting"," sur 5 actifs");
        updated.Text=failed?T("No signal","Indisponible"):fleet==null?T("Connecting…","Connexion…"):
            T("Updated ","Actualisé il y a ")+(int)Math.Max(0,Math.Floor(fleet.ServerTime-fleet.Generated+(tick-fleet.Received)/1000d))+T("s ago"," s");
        if(!failed&&!checkingJoin && tick>=messageUntil)serverNotice.Text="";
        quick.Content=best==null?T("Quick join Mix","Accès rapide Mix"):T("Quick join  ·  ","Accès rapide  ·  ")+best.Label+"  ↗";
        Enable(quick,best!=null&&!checkingJoin);Enable(refresh,serverRequest==null);
    }

    FrameworkElement ServersPage(){
        serverTiles.Clear();
        totals=Txt("",15,ink,true);
        updated=Txt("",12,mute);
        serverNotice=Txt("",12.5,gold,true,M(0,4));
        quick=Btn("",()=>_=ReadServers(true),true);quick.MinWidth=156;
        quick.ToolTip=T("Join the busiest available team lobby taking searches. FFA is separate.",
            "Accès au salon en équipe le plus actif disponible. Le chacun pour soi reste indépendant.");
        refresh=Btn(T("Refresh","Actualiser"),()=>_=ReadServers());refresh.Margin=M(0,0,8);
        var summary=Box(Split(1,Join(false,totals,updated),Join(true,refresh,quick),9),panel,14);
        summary.Margin=M(0,0,0,14);
        var list=Join(false,summary);
        foreach(var r in ServerFeed.Empty(LobbyState.Waiting)){
            var stateLabel=Txt("",12,mute,true,M(0,4));
            var mode=Txt("",12,mute,false,M(0,4));
            var map=Txt("",14.5,ink,true);
            var players=Txt("",14.5,ink,true);
            var seats=Txt("",11.5,mute);
            var meter=new UniformGrid{Rows=1,Columns=r.IsMix?16:17,Height=5,Margin=M(0,8,0,0)};
            for(int i=0;i<meter.Columns;i++)
                meter.Children.Add(new Border{CornerRadius=new CornerRadius(1),Margin=M(0,0,2)});
            var button=Btn(T("Join  ↗","Rejoindre  ↗"),()=>_=ReadServers(true,r.Id));
            button.Foreground=gold;button.Width=draft.French?108:92;
            button.VerticalAlignment=VerticalAlignment.Center;
            var who=Join(false,Txt(r.Label,17,ink,true),stateLabel);
            var where=Join(false,map,mode);
            var fill=Join(false,Split(1,players,seats,4),meter);
            fill.VerticalAlignment=VerticalAlignment.Center;
            var content=Split(1,Split(.275,who,Split(.56,where,fill,16),9),button,22);
            var card=Box(content,rail,14,9);
            card.Margin=M(0,0,0,8);list.Children.Add(card);
            serverTiles[r.Id]=new(stateLabel,mode,map,players,seats,meter,button);
        }
        list.Children.Add(serverNotice);
        list.Children.Add(Txt(T("Refreshes every 4 seconds. Loading players may reserve seats. Join opens Steam.",
            "Actualisation toutes les 4 secondes. Le chargement peut réserver des places. Rejoindre ouvre Steam."),12,mute,false,M(0,8)));
        if(SampleConfig!=null)fleet=DemoFleet;
        PaintServers();
        return list;
    }
}
