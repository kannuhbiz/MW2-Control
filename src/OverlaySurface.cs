using System.Windows;
using System.Windows.Media;

namespace MW2Control;

// The exact same drawing code powers the in-app example and the external panel.
internal sealed class OverlaySurface : FrameworkElement {
    static Brush BrushOf(string color)=>new SolidColorBrush((Color)ColorConverter.ConvertFromString(color));
    static readonly string[] Palette=["#FFC257","#55E1BF","#83B9FF","#EEA0FB","#FFFFFF"];
    static readonly Typeface Bold=new(new FontFamily("Segoe UI"),FontStyles.Normal,FontWeights.SemiBold,FontStretches.Normal);
    static readonly Typeface Mono=new("Consolas");
    Snapshot value=Snapshot.Demo();
    OverlayOptions style=new();
    bool frames,network;
    public void Present(Snapshot data,OverlayOptions options,bool fps,bool ping){
        value=data;style=options;frames=fps;network=ping&&!(options.Minimal&&fps);
        int Blocks(bool on,bool graph)=>on?32+(graph?22:0):0;
        Width=options.Minimal&&fps?106:238;
        Height=options.Minimal&&fps?34:14+Blocks(frames,options.FramePlot)+Blocks(network,options.NetPlot)+(frames&&network?6:0);
        InvalidateVisual();
    }
    protected override void OnRender(DrawingContext dc){
        base.OnRender(dc);
        var accent=BrushOf(Palette[style.Color]);
        var pale=BrushOf("#BCD0DD");var green=BrushOf("#58E0BD");
        bool compact=style.Minimal&&frames;
        double networkY=frames?44+(style.FramePlot?22:0):6;
        if(style.BackgroundOpacity>0){
            dc.PushOpacity(style.BackgroundOpacity/100d);
            var frame=new Rect(.5,.5,Width-1,Height-1);
            dc.DrawRoundedRectangle(BrushOf("#F608111A"),new Pen(BrushOf("#55627380"),1),frame,8,8);
            dc.DrawRoundedRectangle(accent,null,new Rect(0,7,3,Height-14),1.5,1.5);
            if(frames&&network)
                dc.DrawLine(new Pen(BrushOf("#29363D"),1),new Point(12,networkY-4),new Point(225,networkY-4));
            void Guide(double top)=>dc.DrawLine(new Pen(BrushOf("#354954"),.7),new Point(13,top+17),new Point(224,top+17));
            if(frames&&!compact&&style.FramePlot)Guide(38);
            if(network&&style.NetPlot)Guide(networkY+32);
            dc.Pop();
        }
        dc.PushOpacity(style.Opacity/100d);
        void Print(string s,double x,double y,double size,Brush color,bool mono=false){
            var text=new FormattedText(s,CultureInfo.InvariantCulture,FlowDirection.LeftToRight,
                mono?Mono:Bold,size,color,VisualTreeHelper.GetDpi(this).PixelsPerDip);
            dc.DrawText(text,new Point(x,y));
        }
        static string N(double? n,string f="0")=>n?.ToString(f,CultureInfo.InvariantCulture)??"—";
        void Graph(double?[] input,double top,Brush brush){
            const int x=13,w=211,h=17;
            var observed=input.OfType<double>().ToArray();
            if(observed.Length==0)return;
            double min=Math.Max(0,observed.Min()*.82),max=Math.Max(min+1,observed.Max()*1.06);
            var plot=new StreamGeometry();
            using(var p=plot.Open()){
                bool point=false;
                for(int i=0;i<input.Length;i++){
                    if(input[i] is not double v){point=false;continue;}
                    var pt=new Point(x+(60-input.Length+i)*w/59.0,top+h*(1-(v-min)/(max-min)));
                    if(!point)p.BeginFigure(pt,false,false);else p.LineTo(pt,true,true);
                    point=true;
                }
            }
            plot.Freeze();
            dc.DrawGeometry(null,new Pen(brush,1.4),plot);
        }
        double y=compact?0:6;
        if(frames){
            Print(N(value.Fps),12,y+1,20,accent);
            Print("FPS",65,y+11,11,pale);
            if(!compact&&style.Low){Print("1% LOW",110,y+1,9,pale);Print(N(value.Low),110,y+13,14,Brushes.White,true);}
            if(!compact&&style.Time){Print("FRAME ms",169,y+1,9,pale);Print(N(value.FrameMs,"0.00"),169,y+13,14,Brushes.White,true);}
            if(!compact&&style.FramePlot)Graph(value.FrameGraph,38,accent);
        }
        if(network){
            y=networkY;
            Print(N(value.Ping),12,y+1,20,green);Print("ms",54,y+10,12,pale);
            Print(value.Ping==null?"WAITING":"PING",90,y+9,11,pale);
            if(style.Jitter){Print("JITTER ms",169,y+1,9,pale);Print(N(value.Jitter,"0.0"),169,y+13,14,Brushes.White,true);}
            if(style.NetPlot)Graph(value.PingGraph,y+32,green);
        }
        dc.Pop();
    }
}
