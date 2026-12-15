namespace MW2Control;

internal sealed class OverlayOptions : System.Text.Json.Serialization.IJsonOnDeserialized {
    public int Corner {get;set;}=1;
    public int Scale {get;set;}=100;
    public int Opacity {get;set;}=85;
    int? backgroundOpacity;
    public int BackgroundOpacity {get=>backgroundOpacity??85;set=>backgroundOpacity=value;}
    public int? LastBackgroundOpacity {get;set;}
    public void AdjustBackground(int value){
        if(value==0&&BackgroundOpacity>0)LastBackgroundOpacity=BackgroundOpacity;
        BackgroundOpacity=value;
    }
    // Older profiles used a single percentage for both layers.
    void System.Text.Json.Serialization.IJsonOnDeserialized.OnDeserialized()=>backgroundOpacity??=Opacity;
    public int Color {get;set;}
    public int Shortcut {get;set;}=8;
    public int Inset {get;set;}=24;
    public bool Minimal {get;set;}
    public bool Low {get;set;}=true;
    public bool Time {get;set;}=true;
    public bool Jitter {get;set;}=true;
    public bool FramePlot {get;set;}=true;
    public bool NetPlot {get;set;}=true;
    public void Validate(){
        if(Corner is <0 or >3||Scale is <60 or >200||Opacity is <15 or >100||BackgroundOpacity is <0 or >100||
           LastBackgroundOpacity is <1 or >100||
           Color is <0 or >4||Inset is <0 or >200||Shortcut is not (0 or 6 or 7 or 8 or 9 or 10 or 11))
            throw new InvalidDataException("Invalid overlay preferences.");
    }
}

internal sealed record Snapshot(double? Fps,double? Low,double? FrameMs,double? Ping,double? Jitter,
    double?[] FrameGraph,double?[] PingGraph,string Frames,string Network) {
    public static Snapshot Demo()=>new(296,218,3.38,58,2.7,
        Enumerable.Range(0,60).Select(i=>(double?)(3.38+.4*Math.Sin(i*.73)+.27*Math.Cos(i*2)+(i%17==5?2.5:0))).ToArray(),
        Enumerable.Range(0,60).Select(i=>(double?)(56+4*Math.Cos(i*.5)+Math.Sin(i*2)+(i%21==0?10:0))).ToArray(),"D3D9","Score");
}

internal sealed class Metrics {
    const int GraphSize=60;
    readonly Queue<long> times=new();
    readonly Queue<(long At,uint Count)> cycles=new();
    readonly Queue<(long At,int Ping)> pings=new();
    readonly Queue<double?> frames=new(),net=new();
    long? lastPresent,lastCycle,lastNet;
    NetSample? previous;
    public int Resets {get;private set;}
    static void Push(Queue<double?> q,double? value){
        if(q.Count>=GraphSize)q.Dequeue();q.Enqueue(value);
    }
    public Snapshot Sample(long now,IEnumerable<long> events,uint? counter,NetSample? packet,string source){
        foreach(long t in events){
            if(times.Count>0 && t<=lastPresent) continue;
            if(lastPresent is long before && t-before>2*Stopwatch.Frequency){times.Clear();frames.Clear();}
            times.Enqueue(t);
            lastPresent=t;
            while(times.Count>8192||t-times.Peek()>Stopwatch.Frequency*5)times.Dequeue();
            lastCycle=now;
        }
        if(counter.HasValue){
            if(cycles.Count>0 && counter.Value<cycles.Peek().Count) cycles.Clear();
            cycles.Enqueue((now,counter.Value));
            while(cycles.Count>1 && now-cycles.Peek().At>1100)cycles.Dequeue();
        }
        double? fps=null,low=null,ms=null;
        string mode="Waiting";
        if(times.Count>=3 && lastCycle is long rx && now-rx<=1800){
            long[] stamps=times.ToArray();
            int start=Array.FindIndex(stamps,t=>stamps[^1]-t<=Stopwatch.Frequency);
            long span=stamps[^1]-stamps[start];
            if(span>=Stopwatch.Frequency/4){
                fps=(stamps.Length-start-1)*(double)Stopwatch.Frequency/span;
                ms=1000/fps;mode=source;
                if(stamps.Length>=101){
                    long[] intervals=new long[stamps.Length-1];
                    for(int i=0;i<intervals.Length;i++)intervals[i]=stamps[i+1]-stamps[i];
                    Array.Sort(intervals);
                    int slow=(intervals.Length+99)/100;
                    low=Stopwatch.Frequency/intervals.TakeLast(slow).Average();
                }
            }
        }
        if(!fps.HasValue && cycles.Count>=2 && counter.HasValue){
            var (t,n)=cycles.Peek();
            if(now-t>=450&&counter.Value>n){fps=1000.0*(counter.Value-n)/(now-t);ms=1000/fps;mode="Engine";}
        }
        if(fps is >2000 or <=0){fps=ms=low=null;mode="Waiting";}
        if(lastNet is long last && now-last>2000){pings.Clear();lastNet=null;net.Clear();}
        if(packet is NetSample v && v.Ping is >0 and <999 && v.Sequence>0 && v.ServerTime>0){
            bool newPacket=previous is not NetSample prior ||
                           (prior.Sequence!=v.Sequence && prior.ServerTime!=v.ServerTime);
            if(newPacket){
                if(previous is NetSample old && (old.Source!=v.Source||v.ServerTime<old.ServerTime||v.Sequence<old.Sequence)){
                    pings.Clear();net.Clear();Resets++;
                }
                pings.Enqueue((now,v.Ping));
                while(pings.Count>60 || pings.Peek().At<now-10000)pings.Dequeue();
                lastNet=now;previous=v;
            }
        }
        double? ping=pings.Count>0?previous?.Ping:null;
        double? jitter=null;
        if(pings.Count>=3){
            var seq=pings.Select(x=>x.Ping).ToArray();
            jitter=seq.Zip(seq.Skip(1),(a,b)=>Math.Abs(a-b)).Average();
        }
        Push(frames,ms);Push(net,ping);
        return new(fps,low,ms,ping,jitter,frames.ToArray(),net.ToArray(),mode,ping.HasValue?previous!.Value.Source:"Waiting");
    }
}
