using System.Windows;
using System.Text.Json;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace MW2Control;
internal static class OverlayChecks {
    internal static void Editor(FrameworkElement root,Action<bool,string> check){
        static IEnumerable<DependencyObject> Tree(DependencyObject el){
            yield return el;
            for(int i=0;i<VisualTreeHelper.GetChildrenCount(el);i++)
                foreach(var c in Tree(VisualTreeHelper.GetChild(el,i)))yield return c;
        }
        T Control<T>(string id) where T:DependencyObject=>Tree(root).OfType<T>().Single(c=>AutomationProperties.GetAutomationId(c)==id);
        var demo=Control<OverlaySurface>("panel-preview");
        var distance=Control<Slider>("edge-distance");
        double saved=distance.Value;
        distance.Value=0;root.UpdateLayout();
        var x=Canvas.GetLeft(demo);var y=Canvas.GetTop(demo);
        distance.Value=200;root.UpdateLayout();
        check(x-Canvas.GetLeft(demo)==50 && Canvas.GetTop(demo)-y==50,"preview moves inward on both axes");
        distance.Value=saved;
        var bg=Control<Slider>("background-opacity");
        var fg=Control<Slider>("content-opacity");
        var clear=Control<Button>("toggle-background");
        var original=bg.Value;var text=fg.Value;
        bg.Value=40;clear.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        check(bg.Value==0&&fg.Value==text,"clear affects only the backdrop");
        clear.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        check(bg.Value==40&&fg.Value==text,"restore reuses the last slider value");
        bg.Value=original;root.UpdateLayout();
    }

    static void Layers(Action<bool,string> check){
        var legacy=JsonSerializer.Deserialize<OverlayOptions>("""{"Opacity":75,"Inset":12}""")!;
        check(legacy.BackgroundOpacity==75&&legacy.Opacity==75&&legacy.Inset==12,"legacy panel opacity migrated");
        legacy.AdjustBackground(0);
        var saved=JsonSerializer.Deserialize<OverlayOptions>(JsonSerializer.Serialize(legacy))!;
        saved.Validate();
        check(saved.BackgroundOpacity==0&&saved.Opacity==75&&saved.LastBackgroundOpacity==75,"transparent background and restore value persist independently");
        foreach(int i in new[]{-1,101}){
            try{new OverlayOptions{BackgroundOpacity=i}.Validate();throw new Exception("bad background accepted");}
            catch(InvalidDataException){}
        }
        var panel=new OverlaySurface();
        foreach(var (fps,ping,mini) in new[]{(true,true,false),(false,true,false),(true,false,false),(true,false,true)}){
            RenderTargetBitmap Render(int back,int front){
                panel.Present(Snapshot.Demo(),new OverlayOptions{BackgroundOpacity=back,Opacity=front,Minimal=mini},fps,ping);
                var size=new Size(panel.Width,panel.Height);
                panel.Measure(size);panel.Arrange(new Rect(size));panel.UpdateLayout();
                var bmp=new RenderTargetBitmap((int)size.Width*2,(int)size.Height*2,192,192,PixelFormats.Pbgra32);
                bmp.Render(panel);return bmp;
            }
            static byte[] Pixels(RenderTargetBitmap bmp) {
                var pixels=new byte[bmp.PixelWidth*bmp.PixelHeight*4];
                bmp.CopyPixels(pixels,bmp.PixelWidth*4,0);
                return pixels;
            }
            var blank=Render(0,100);
            int w=blank.PixelWidth;
            var transparent=Pixels(blank);var mid=Pixels(Render(50,100));var solid=Pixels(Render(100,100));
            var dim=Pixels(Render(0,50));
            int A(byte[] px,int x,int y)=>px[(y*w+x)*4+3];
            check(A(transparent,12,20)==0&&A(transparent,2,34)==0&&A(transparent,w-1,30)==0&&
                A(mid,12,20)>95&&A(mid,12,20)<155&&A(solid,12,20)>235,"backdrop, outline and stripe fade independently");
            int Peak(int from,int to,byte[] px){
                int peak=0;
                for(int j=from;j<to;j++)for(int x=20;x<w-12;x++)peak=Math.Max(peak,A(px,x,j));
                return peak;
            }
            check(Peak(6,62,transparent)>220&&Peak(6,62,dim) is >90 and <155,"text remains visible and separately adjustable");
            if(!mini)check(Peak(76,112,transparent)>220,"transparent graph remains visible");
            if(fps&&ping){
                check(Peak(120,128,transparent)==0&&Peak(198,236,transparent)>220,"no divider, network plot preserved");
                var image=new PngBitmapEncoder();image.Frames.Add(BitmapFrame.Create(blank));
                using var output=File.Create("overlay-clear.png");image.Save(output);
            }
        }
    }
    internal static void Run(Action<bool,string> check){
        Layers(check);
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
        for(int corner=0;corner<4;corner++){
            var a=OverlayWindow.Position(rect,238,128,corner,0);
            var b=OverlayWindow.Position(rect,238,128,corner,200);
            check((b.X-a.X,b.Y-a.Y)==(corner%2==0?200:-200,corner<2?200:-200),"corner distance "+corner);
        }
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
