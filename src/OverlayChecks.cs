using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace MW2Control;
internal static class OverlayChecks {
    internal static void Run(Action<bool,string> check){
        check(OverlayCheck.Availability(0)?.Contains("Waiting")==true && OverlayCheck.Availability(1)==null &&
              OverlayCheck.Availability(2)?.Contains("More than one")==true,"offline and multiple-instance diagnostics");
        var p=new Profile();p.Values["cg_drawFPS"]=p.Values["drawLagometer"]=1;
        var fake=new Dummy();using var trial=new Session(fake);
        check(p.Frames&&p.Network&&p.NativeCount==0&&trial.Apply(p)&&fake.Writes==0,"legacy toggles use external panel without native writes");
        static long T(double ms)=>(long)Math.Round(ms*Stopwatch.Frequency/1000);
        static bool Near(double? n,double target)=>n!=null&&Math.Abs(n.Value-target)<.05;
        var stream=new Metrics();
        var r=stream.Sample(1050,Enumerable.Range(0,251).Select(i=>T(i*4)),100,new(10,1000,50),"D3D9");
        check(Near(r.Fps,250)&&Near(r.Low,250)&&Near(r.FrameMs,4),"measured 250 FPS, 4 ms frame time and 1% low");
        r=stream.Sample(1200,[],145,new(12,1100,62),"D3D9");
        r=stream.Sample(1400,[],205,new(14,1200,58),"D3D9");
        check(r.Ping==58&&Near(r.Jitter,8),"score and mean successive jitter");
        r=stream.Sample(3500,[],205,new(14,1200,58),"D3D9");
        check(r.Fps==null&&r.Ping==null&&r.Low==null,"stale observations expire");
        r=stream.Sample(3600,[],209,new(22,1400,999),"D3D9");
        check(r.Ping==null,"ignore sentinel ping");
        r=stream.Sample(3700,[],216,new(1,10,27),"D3D9");
        check(stream.Resets==1&&r.Ping==27&&r.Jitter==null,"reset on map or sequence change");
        var engine=new Metrics();
        engine.Sample(0,[],1000,null,"No trace");
        r=engine.Sample(1000,[],1125,null,"No trace");
        check(r.Frames=="Engine"&&Near(r.Fps,125)&&r.Low==null&&Near(r.FrameMs,8),"engine counter fallback without fabricated lows");
        var slow=new Metrics().Sample(1500,Enumerable.Range(0,101).Select(i=>T(i<100?i*5:525)),null,null,"DXGI");
        check(Near(slow.Low,1000d/30),"slowest percentile includes real frame spike");
        for(int i=0;i<500;i++)r=stream.Sample(4000+200*i,[],(uint)i,null,"DXGI");
        check(r.FrameGraph.Length==60&&r.PingGraph.Length==60,"bounded rolling series");
        var rect=new OverlayWindow.Box{X=-1920,Y=100,Right=0,Bottom=1180};
        check(OverlayWindow.Position(rect,200,75,1,20)==(-220,120)&&OverlayWindow.Position(rect,200,75,2,20)==(-1900,1085),
            "corner placement and negative monitor coordinates");
        check(OverlayWindow.Position(rect,2000,1700,3,140)==(-1920,100),"small client rectangle clamps safely");
        var native=new OverlayWindow();
        try{
            check(native.NonInteractive&&!native.ShowActivated&&!native.ShowInTaskbar&&!native.IsVisible,"hidden check of click-through no-activation styles");
            native.Shortcut(8);
            if(native.KeyError)check(native.KeyError,"shortcut conflict reported");
            else check(true,"default shortcut registered");
            native.Shortcut(0);
            check(!native.KeyError,"shortcut released");
        }
        finally{native.Close();}
        foreach(var opts in new[]{new OverlayOptions{Opacity=0},new OverlayOptions{Corner=4},new OverlayOptions{Scale=201},new OverlayOptions{Color=5},new OverlayOptions{Shortcut=1}}){
            try{opts.Validate();throw new Exception("Unsafe settings accepted");}catch(InvalidDataException){}
        }
        check(true,"invalid layout preferences rejected");
        var demo=new OverlaySurface();
        foreach(var (fps,ping,mini) in new[]{(true,true,false),(false,true,false),(true,false,false),(true,true,true)}){
            demo.Present(Snapshot.Demo(),new OverlayOptions{Minimal=mini},fps,ping);
            var size=new Size(demo.Width,demo.Height);
            demo.Measure(size);demo.Arrange(new Rect(size));demo.UpdateLayout();
            var bitmap=new RenderTargetBitmap((int)demo.Width*2,(int)demo.Height*2,192,192,PixelFormats.Pbgra32);
            bitmap.Render(demo);
            var png=new PngBitmapEncoder();png.Frames.Add(BitmapFrame.Create(bitmap));
            using var f=File.Create(mini?"overlay-small.png":fps&&ping?"overlay.png":fps?"overlay-frame.png":"overlay-ping.png");png.Save(f);
            check(f.Length>500,"sample panel rendered "+demo.Width+" × "+demo.Height);
        }
    }
    sealed class Dummy : IDisplay {
        public bool Alive=>true;
        public int Writes;
        public int? Read(Setting s)=>null;
        public bool Change(Setting d,int old,int value){Writes++;return false;}
        public void Dispose(){}
    }
}
