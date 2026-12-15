using System.Text.Json;
using System.Threading;

namespace MW2Control;

internal static class ServerChecks {
    const long Now=1800000000;
    const string Valid="steam://joinlobby/10190/109775212345678901/76561190000000001";
    static object Row(string id,int n,int seats,string map="Terminal",string mode="Team Deathmatch",bool standby=false,
                      string link=Valid,int age=0,int duration=60,bool over=false,int? roster=null,string state="match")=>
        new{id,state,players=n,max_players=id=="ffa"?17:16,lobby_open=seats,observed=Now-age,
            live=new{started=Now-duration,over,players=Enumerable.Repeat(new{},roster??n).ToArray()},
            join=link,map_name=map,mode_name=mode,mix_search=standby?"standby":"open"};
    static Fleet Fixture(params object[] rows)=>ServerFeed.Parse(
        JsonSerializer.SerializeToUtf8Bytes(new{generated=Now,servers=rows}),Now,Environment.TickCount64);
    public static Fleet Run(Action<bool,string> check){
        var demo=Fixture(Row("ffa",12,5,"Invasion","Free-for-All"),Row("mix",16,0),
            Row("mix2",14,2,"Favela","Domination"),Row("mix3",9,7,"Estate",standby:true),
            Row("mix4",12,3,"Wasteland"),Row("mw3",15,1));
        check(demo.Rows.Length==5&&demo.Rows[^1].Id=="ffa"&&demo.Rows[0].Full,"fixed five-server order, exclude other games");
        check(Fleet.Best(demo.Rows)?.Id=="mix2","quick join prefers the busiest available Mix");
        check(Fleet.Best(Fixture(Row("mix3",12,2,standby:true),Row("mix4",7,8)).Rows)?.Id=="mix4","honor discovery priority");
        check(Fleet.Best(Fixture(Row("ffa",15,2),Row("mix3",9,7,standby:true)).Rows)?.Id=="mix3","direct lobby fallback");
        check(Fleet.Best(Fixture(Row("mix3",9,7),Row("mix",9,7)).Rows)?.Id=="mix","tie break by server number");
        var reserve=Fixture(Row("mix",12,0),Row("ffa",14,3));
        check(reserve.Target(null,reserve.Received)==null&&reserve.Target("ffa",reserve.Received)==Valid,"full reservations and FFA separation");
        foreach(object invalid in new[]{Row("mix",8,9),Row("mix",8,4,roster:3),Row("mix",1,11,duration:2),Row("mix",1,11,over:true),
            Row("mix",10,6,age:12),Row("mix",0,1,state:"offline"),Row("mix",1,10,age:-4),new{id="mix",state="match"}}){
            var f=Fixture(invalid);
            check(!f.Rows[0].CanJoin&&f.Target(null,f.Received)==null,"guard incomplete, stale, transitioning or offline lobby");
        }
        var dup=Fixture(Row("mix",1,7),Row("mix",2,8));
        check(!dup.Rows[0].CanJoin,"reject duplicate identifiers");
        check(demo.Target("mix2",demo.Received+11000)==null&&demo.Target(null,demo.Received+31000)==null,"expire buttons without another successful response");
        var seen=new List<string>();
        foreach(string invalid in new[]{Valid+"\n",Valid+"/../",Valid+"?x",Valid.Replace("10190","42690"),"file:///wrong",
                "https://example.org",Valid.Replace("/109775212345678901/","/99999999999999999999/"),Valid+" extra","steam://rungameid/10190"}){
            if(ServerFeed.OpenSteam(invalid,seen.Add))throw new Exception("Disallowed Steam launch.");
        }
        check(ServerFeed.OpenSteam(demo.Target("mix2",demo.Received),seen.Add)&&seen.SequenceEqual([Valid]),"only app 10190 lobby URLs reach the mock launcher");
        string changed=Valid.Replace("109775212345678901","109775212345678902");
        var next=Fixture(Row("mix2",16,0),Row("mix3",11,4,link:changed),Row("ffa",12,5,link:Valid));
        check(next.Target("mix2",next.Received)==null && next.Target("mix3",next.Received)==changed &&
            next.Target("ffa",next.Received)==Valid,"a direct join never substitutes another server");
        check(next.Target(null,next.Received)==changed&&next.Target("unknown",next.Received)==null,
            "quick join follows the fresh lobby after the old one fills");
        var stale=Fixture(Row("mix",12,2,age:9),Row("mix2",9,7,link:changed));
        check(stale.Target(null,stale.Received)==Valid&&stale.Target(null,stale.Received+1500)==changed,
            "quick join recalculates when one feed ages out");
        var notReady=Fixture(Row("ffa",0,17,state:"starting"),Row("mix",0,14,state:"lobby"));
        check(notReady.Target("ffa",notReady.Received)==null && notReady.Target("mix",notReady.Received)==Valid &&
            notReady.Target(null,notReady.Received)==null,"only a verified lobby can be joined before a match");
        var partial=Fixture(new{id="mix",players=6,state="match",max_players=16,observed=Now,join=Valid,
            live=new{over=false,started=Now-100,players=new int[6]}});
        check(partial.Rows[0].Players==6&&!partial.Rows[0].CanJoin,"unconfirmed lobby reservations disable Join");
        foreach(long time in new[]{Now-10,Now+31}){
            try{ServerFeed.Parse(JsonSerializer.SerializeToUtf8Bytes(new{generated=Now,servers=Array.Empty<object>()}),time,0);
                throw new Exception("Unexpected timestamp accepted.");}catch(InvalidDataException){}
        }
        check(true,"reject stale and future feeds");
        return demo;
    }

    // Deliberately no Steam handoff. Only this opt-in diagnostic and the visible Servers tab use the feed.
    public static int Diagnose(){
        Directory.CreateDirectory(Storage.Home);
        var summary=new List<string>();
        try{
            var fleet=ServerFeed.Fetch(CancellationToken.None).GetAwaiter().GetResult();
            var live=fleet.Current(Environment.TickCount64);
            foreach(var row in live){
                var count=row.Players.HasValue?$"{row.Players}/{row.Capacity}":"pending";
                summary.Add($"{row.Label}  {row.State}  {row.Map}  {row.Mode}  {count}  open={row.Seats?.ToString()??"unknown"}  join={row.CanJoin}");
            }
            summary.Add("Quick join: "+(Fleet.Best(live)?.Label??"unavailable"));
            return live.Any(s=>s.Players.HasValue)?0:2;
        }catch(Exception e){summary.Add(e.GetType().Name);return 1;}
        finally{File.WriteAllLines(Path.Combine(Storage.Home,"servers.txt"),summary);}
    }
}
