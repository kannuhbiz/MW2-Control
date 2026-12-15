using System.Threading;
using System.Threading.Tasks;
using Microsoft.Diagnostics.Tracing;
using Microsoft.Diagnostics.Tracing.Session;

namespace MW2Control;

internal readonly record struct NetSample(int Sequence,int ServerTime,int Ping,string Source="Score");
internal sealed partial class Iw4Display {
    // Local HUD counters, pinned to the same verified x64 Steam build as the display controls.
    internal uint? EngineFrames()=>Alive && Bytes(image+0x1d26654,4) is byte[] b ? BitConverter.ToUInt32(b) : null;
    internal NetSample? Network(){
        if(!Alive || Bytes(image+0x5c6828,16) is not byte[] info)return null;
        var snap=BitConverter.ToInt64(info,8);
        long offset=snap-image;
        if(offset is not (0x5c6840 or 0x5fa230 or 0x5fa22c))return null;
        if(Bytes(snap+0x3120,16) is not byte[] data)return null;
        int seq=BitConverter.ToInt32(info),t=BitConverter.ToInt32(data,4);
        if(seq<=0||t<=0||BitConverter.ToInt32(data,12) is <1 or >18)return null;
        var local=Bytes(image+0x5c6810,4);
        var count=Bytes(image+0x638920,4);
        int id=local==null?-1:BitConverter.ToInt32(local),rows=count==null?0:BitConverter.ToInt32(count);
        int mine=0;
        if(id is >=0 and <18 && rows is >0 and <=18){
            for(int i=0;i<rows;i++){
                long a=image+0x638958+i*56;
                if(Bytes(a,4) is not byte[] entry||BitConverter.ToInt32(entry)!=id)continue;
                if(Bytes(a,12) is byte[] row&&BitConverter.ToInt32(row)==id)mine=BitConverter.ToInt32(row,8);
                break;
            }
        }
        if(Bytes(image+0x5c6828,16) is not byte[] again||!info.SequenceEqual(again))return null;
        if(mine is >0 and <999)return new(seq,t,mine);
        return null;
    }
}

// Observe Present events for one game PID. No ETL files, frame capture or hooks.
internal sealed class Presents : IDisposable {
    static readonly Guid D3D9=new("783aca0a-790e-4d7f-8451-aa850511c6b9");
    static readonly Guid DXGI=new("ca11c036-0102-4a2d-a6ad-f03cfed5d3c9");
    readonly int pid;
    readonly object gate=new();
    TraceEventSession? session;
    volatile bool stopping;
    volatile string status="Starting";
    public string Status=>status;
    readonly Queue<long> stamps=new();
    Guid source;
    public Presents(int pid){
        this.pid=pid;
        Task.Factory.StartNew(Run,CancellationToken.None,TaskCreationOptions.LongRunning,TaskScheduler.Default);
    }
    void Run(){
        try{
            using var s=new TraceEventSession("MW2Control.Presents."+Environment.ProcessId,
                TraceEventSessionOptions.Create|TraceEventSessionOptions.NoRestartOnCreate|TraceEventSessionOptions.NoPerProcessorBuffering);
            lock(gate){
                if(stopping)return;
                s.BufferSizeMB=4;
                s.BufferQuantumKB=16;
                s.StopOnDispose=true;
                s.EnableProvider(D3D9,TraceEventLevel.Verbose,ulong.MaxValue,new TraceEventProviderOptions{ProcessIDFilter=[pid],EventIDsToEnable=[1]});
                s.EnableProvider(DXGI,TraceEventLevel.Verbose,ulong.MaxValue,new TraceEventProviderOptions{ProcessIDFilter=[pid],EventIDsToEnable=[42]});
                s.Source.AllEvents+=Event;
                session=s;
            }
            status="Waiting";
            s.Source.Process();
        }catch(Exception e){status=e.GetType().Name;}
        finally{lock(gate){session=null;}}
    }
    void Event(TraceEvent e){
        if(stopping||e.ProcessID!=pid)return;
        bool dx=e.ProviderGuid==DXGI&&(int)e.ID==42;
        if(!dx && !(e.ProviderGuid==D3D9&&(int)e.ID==1))return;
        if(dx && e.EventDataLength>=16 && (BitConverter.ToInt32(e.EventData(),12)&1)!=0)return;
        if(source==Guid.Empty){source=e.ProviderGuid;status=dx?"DXGI":"D3D9";}
        if(e.ProviderGuid!=source)return;
        lock(stamps){
            if(stamps.Count>=8192)stamps.Dequeue();
            stamps.Enqueue((long)Math.Round(e.TimeStampRelativeMSec*Stopwatch.Frequency/1000));
        }
    }
    public long[] Drain(){
        lock(stamps){
            if(stamps.Count==0)return [];
            var copy=stamps.ToArray();stamps.Clear();return copy;
        }
    }
    public void Dispose(){
        stopping=true;
        lock(gate){try{session?.Stop(true);}catch(Exception){}}
    }
}

internal static class OverlayCheck {
    internal static string? Availability(int count)=>count switch{
        0=>"Waiting for MW2. Start Steam Multiplayer before measuring. Use a live match for ping readings.",
        1=>null,
        _=>"More than one instance is running. Keep one MW2 Multiplayer instance open and retry."
    };
    public static int Run(){
        var result=new List<string>();
        Directory.CreateDirectory(Storage.Home);
        try{
            Game.Find(new Storage(Storage.Home).Load().GamePath);
            var running=Game.Running();
            if(Availability(running.Length) is string message){result.Add(message);return 3;}
            int id=running[0];
            using var view=new Iw4Display(id,true);
            using var etw=new Presents(id);
            var time=Stopwatch.StartNew();
            var start=view.EngineFrames();var current=start;
            var frames=new List<long>();
            var readings=new List<NetSample>();
            var metrics=new Metrics();
            Snapshot? last=null;
            for(int i=0;i<120&&view.Alive;i++){
                Thread.Sleep(50);
                var batch=etw.Drain();
                frames.AddRange(batch);
                current=view.EngineFrames();
                var net=view.Network();
                last=metrics.Sample(time.ElapsedMilliseconds,batch,current,net,etw.Status);
                if(net.HasValue&&readings.LastOrDefault()!=net.Value)readings.Add(net.Value);
            }
            double seconds=time.Elapsed.TotalSeconds;
            result.Add($"Frame source {etw.Status}, events {frames.Count}, game loop rate {(current-start)/seconds:0.0}");
            if(frames.Count>2)result.Add($"Presents/s {(frames.Count-1)*1.0*Stopwatch.Frequency/(frames[^1]-frames[0]):0.00}");
            result.Add($"Network samples {readings.Count}  scoreboard {readings.Count(s=>s.Source=="Score")}");
            result.Add($"Final panel {last?.Frames} fps {last?.Fps:0.0}, low {last?.Low:0.0}, ms {last?.FrameMs:0.00}, ping {last?.Ping:0}, jitter {last?.Jitter:0.0}");
            if(readings.Count>1)result.Add($"Ping range {readings.Min(x=>x.Ping)}–{readings.Max(x=>x.Ping)} ms, sequence step {readings[^1].Sequence-readings[0].Sequence}, clock step {readings[^1].ServerTime-readings[0].ServerTime}");
            return 0;
        }catch(Exception e){result.Add(e.GetType().Name);return 1;}
        finally{File.WriteAllLines(Path.Combine(Storage.Home,"overlay-check.txt"),result);}
    }
}
