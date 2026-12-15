using System.Net;
using System.Net.Http;
using System.Net.Http.Headers;
using System.Text.Json;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;

namespace MW2Control;

internal enum LobbyState { Waiting,Offline,Starting,Lobby,Match,Loading,Changing,Unknown,Stale }

internal sealed record Lobby(string Id,LobbyState State,int? Players=null,int Capacity=0,
    int? Seats=null,string Map="",string Mode="",bool Direct=false,string? Join=null,long Observed=0) {
    public bool IsMix=>Id!="ffa";
    public bool Full=>Seats==0||(Players.HasValue&&Players>=Capacity);
    public bool CanJoin=>(State is LobbyState.Match or LobbyState.Lobby) && Players.HasValue &&
        Seats is >0 && !Full && ServerFeed.IsJoin(Join);
    public string Label=>Id=="ffa"?"Mix FFA":Id=="mix"?"Mix 1":"Mix "+Id[^1];
    public Lobby At(double now)=>(State is LobbyState.Match or LobbyState.Lobby or LobbyState.Loading or LobbyState.Changing)
        && (Observed<now-10||Observed>now+2)?new(Id,LobbyState.Stale):this;
}

internal sealed record Fleet(long Generated,double ServerTime,long Received,Lobby[] Rows) {
    public Lobby[] Current(long tick){
        var age=(tick-Received)/1000d;
        if(age<0||age>30||ServerTime+age-Generated>30)return ServerFeed.Empty(LobbyState.Stale);
        return Rows.Select(s=>s.At(ServerTime+age)).ToArray();
    }
    public static Lobby? Best(IEnumerable<Lobby> rows)=>rows
        .Where(s=>s.IsMix&&s.State==LobbyState.Match&&s.CanJoin)
        .OrderBy(s=>s.Direct).ThenByDescending(s=>s.Players).ThenBy(s=>s.Id,StringComparer.Ordinal).FirstOrDefault();
    public string? Target(string? id,long tick){
        var rows=Current(tick);
        Lobby? selected=id==null?Best(rows):rows.FirstOrDefault(s=>s.Id==id);
        return selected?.CanJoin==true?selected.Join:null;
    }
}

internal static class ServerFeed {
    public const string Endpoint="https://mw2.gtafpv.com/api/status.json";
    static readonly string[] Order=["mix","mix2","mix3","mix4","ffa"];
    internal static Lobby[] Empty(LobbyState state)=>Order.Select(id=>new Lobby(id,state)).ToArray();
    static readonly HttpClient Http=new(new HttpClientHandler{
        AllowAutoRedirect=false, UseCookies=false, AutomaticDecompression=DecompressionMethods.GZip|DecompressionMethods.Deflate|DecompressionMethods.Brotli
    }){Timeout=TimeSpan.FromSeconds(7.5),MaxResponseContentBufferSize=512*1024};

    public static bool IsJoin(string? link){
        if(link==null||link.Length>70||!Regex.IsMatch(link,@"\Asteam://joinlobby/10190/[1-9][0-9]{5,19}/7656119[0-9]{10}\z",RegexOptions.CultureInvariant))return false;
        return ulong.TryParse(link.Split('/')[4],NumberStyles.None,CultureInfo.InvariantCulture,out _);
    }
    internal static bool OpenSteam(string? link,Action<string> open){
        if(!IsJoin(link))return false;
        open(link!);return true;
    }
    static JsonElement Field(JsonElement el,string key)=>
        el.ValueKind==JsonValueKind.Object && el.TryGetProperty(key,out var result)?result:default;
    static long? Number(JsonElement el,string key){
        var node=Field(el,key);
        return node.ValueKind==JsonValueKind.Number&&node.TryGetInt64(out var i)&&i>=0?i:null;
    }
    static string Text(JsonElement el,string key,int limit=48){
        var field=Field(el,key);
        var s=field.ValueKind==JsonValueKind.String?field.GetString():"";
        return string.IsNullOrWhiteSpace(s)||s.Length>limit||s.Any(c=>char.IsControl(c)||char.GetUnicodeCategory(c)==UnicodeCategory.Format)?"":s;
    }
    static Lobby ParseLobby(string id,JsonElement s,double now){
        var state=Text(s,"state");
        if(state=="offline")return new(id,LobbyState.Offline);
        if(state=="starting")return new(id,LobbyState.Starting);
        if(state is not ("match" or "lobby"))return new(id,LobbyState.Unknown);
        long observed=Number(s,"observed")??0;
        if(observed<now-10 || observed>now+2)return new(id,LobbyState.Stale);
        int capacity=id=="ffa"?17:16;
        if(Number(s,"max_players")!=capacity)return new(id,LobbyState.Unknown);
        long? players=Number(s,"players"), seats=Number(s,"lobby_open");
        bool valid=players.HasValue && players<=capacity;
        string map=Text(s,"map_name"),mode=Text(s,"mode_name");
        if(state=="match"){
            var live=Field(s,"live");
            var roster=Field(live,"players");
            var start=Number(live,"started");
            if(Field(live,"over").ValueKind==JsonValueKind.True)
                return new(id,LobbyState.Changing,Map:Text(live,"next_map_name"),Observed:observed);
            if(!valid||start is null or 0 || start>observed+2 || Field(live,"over").ValueKind!=JsonValueKind.False||
               roster.ValueKind!=JsonValueKind.Array||roster.GetArrayLength()!=players)
                return new(id,LobbyState.Unknown,Map:map,Mode:mode,Observed:observed);
            if(observed-start<20&&seats!=null&&players+seats<capacity)
                return new(id,LobbyState.Loading,Map:map,Mode:mode,Observed:observed);
        }else if(!valid||players!=0)return new(id,LobbyState.Unknown);
        string join=Text(s,"join",70);
        if(seats==null||seats>capacity||players+seats>capacity)seats=null;
        return new Lobby(id,state=="match"?LobbyState.Match:LobbyState.Lobby,(int?)players,capacity,(int?)seats,
                         map,mode,Text(s,"mix_search")=="standby",IsJoin(join)?join:null,observed);
    }
    public static Fleet Parse(ReadOnlyMemory<byte> bytes,double serverTime,long tick){
        using var doc=JsonDocument.Parse(bytes,new JsonDocumentOptions{MaxDepth=20});
        var root=doc.RootElement;
        var entries=Field(root,"servers");
        if(Number(root,"generated") is not long ts||ts<=0||entries.ValueKind!=JsonValueKind.Array||entries.GetArrayLength()>32||
            ts>serverTime+2||serverTime-ts>30)throw new InvalidDataException("Server list unavailable or outdated.");
        var rows=Empty(LobbyState.Unknown);
        var seen=new HashSet<string>();
        foreach(var item in entries.EnumerateArray()){
            var id=Text(item,"id");
            var index=Array.IndexOf(Order,id);
            if(index<0)continue;
            rows[index]=seen.Add(id)?ParseLobby(id,item,serverTime):new Lobby(id,LobbyState.Unknown);
        }
        // Publish only counts, map/mode labels and a validated MW2 lobby URI. No roster data is kept.
        return new(ts,serverTime,tick,rows);
    }
    public static async Task<Fleet> Fetch(CancellationToken ct){
        using var req=new HttpRequestMessage(HttpMethod.Get,Endpoint);
        req.Headers.UserAgent.ParseAdd("MW2Control/1.4");
        req.Headers.CacheControl=new CacheControlHeaderValue{NoCache=true,NoStore=true};
        long began=Environment.TickCount64;
        using var response=await Http.SendAsync(req,ct).ConfigureAwait(false);
        response.EnsureSuccessStatusCode();
        var bytes=await response.Content.ReadAsByteArrayAsync(ct).ConfigureAwait(false);
        long end=Environment.TickCount64;
        double now=response.Headers.Date is DateTimeOffset date
            ?date.ToUnixTimeSeconds()+.5+(end-began)/2000d+(response.Headers.Age?.TotalSeconds??0)
            :DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()/1000d;
        if(end-began>7500)throw new InvalidDataException();
        return Parse(bytes,now,end);
    }
}
