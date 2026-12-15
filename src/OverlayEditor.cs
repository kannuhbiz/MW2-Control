using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace MW2Control;
internal sealed partial class Shell {
    TextBlock? overlayState;
    FrameworkElement OverlayEditor(){
        var o=draft.Overlay;
        var p=draft.Selected;
        var demo=new OverlaySurface {HorizontalAlignment=HorizontalAlignment.Center,VerticalAlignment=VerticalAlignment.Center};
        var empty=Txt(T("Choose FPS or network below.","Choisissez IPS ou réseau."),13,mute);
        empty.HorizontalAlignment=HorizontalAlignment.Center;
        var block=new Grid{Height=134};
        block.Children.Add(demo);block.Children.Add(empty);
        var preview=Box(Join(false,Split(1,Txt(T("PREVIEW   /   SAMPLE DATA","APERÇU   /   EXEMPLE"),10.5,mute,true),
            overlayState=Txt("—",11,gold,true),8),block),Hex(light?"D5E1EC":"202E3A"),12);
        overlayState.MaxWidth=144;
        preview.Margin=M(0,0,0,10);
        void Paint(){
            bool on=p.Frames||p.Network;
            empty.Visibility=on?Visibility.Collapsed:Visibility.Visible;
            demo.Visibility=on?Visibility.Visible:Visibility.Collapsed;
            if(on){
                demo.Present(Snapshot.Demo(),o,p.Frames,p.Network);
                double scale=Math.Min(o.Scale/100d,Math.Min(320/demo.Width,130/demo.Height));
                demo.LayoutTransform=new ScaleTransform(scale,scale);
            }
        }
        var panel=Stack();
        var toggles=new UniformGrid{Columns=2};
        var main=Join(false,Txt(T("Show in MW2","Afficher dans MW2"),15,ink,true,M(0,0,0,6)),toggles);
        void Toggle(string text,Func<bool> get,Action<bool> change){
            var b=Btn(text,()=>{change(!get());dirty=true;Build();},false,get());
            b.Padding=new(4,6,4,6);
            b.MinHeight=34;
            b.Margin=M(0,0,5,5);
            b.Content=Join(true,Txt(get()?"●":"○",11,get()?gold:mute,false,M(0,0,7)),Txt(text,12.5,get()?gold:ink,true));
            AutomationProperties.SetName(b,text);
            AutomationProperties.SetItemStatus(b,get()?"On":"Off");
            toggles.Children.Add(b);
        }
        void Enable(string key,bool on){
            if(on)p.Values[key]=1;else p.Values.Remove(key);
            o.Minimal=false;
        }
        Toggle(T("FPS counter","Compteur IPS"),()=>p.Frames,b=>Enable("cg_drawFPS",b));
        Toggle(T("Network","Réseau"),()=>p.Network,b=>Enable("drawLagometer",b));
        Toggle(T("FPS only","IPS seuls"),()=>o.Minimal&&p.Frames,b=>{o.Minimal=b;if(b)p.Values["cg_drawFPS"]=1;});
        Toggle(T("1% low","1 % bas"),()=>o.Low,b=>{o.Low=b;if(b)Enable("cg_drawFPS",true);});
        Toggle(T("Frame time","Temps d’image"),()=>o.Time,b=>{o.Time=b;if(b)Enable("cg_drawFPS",true);});
        Toggle(T("Jitter","Gigue"),()=>o.Jitter,b=>{o.Jitter=b;if(b)Enable("drawLagometer",true);});
        Toggle(T("Frame graph","Courbe image"),()=>o.FramePlot,b=>{o.FramePlot=b;if(b)Enable("cg_drawFPS",true);});
        Toggle(T("Ping graph","Courbe ping"),()=>o.NetPlot,b=>{o.NetPlot=b;if(b)Enable("drawLagometer",true);});
        var select=Stack();
        void Choices(string label,string[] names,int index,Action<int> choose){
            var b=Btn(names[index]+"   ▾",()=>{});
            b.Padding=new(9,6,9,6);b.MinHeight=32;b.MinWidth=125;
            b.Click+=(_,_)=>{
                var ctx=new ContextMenu{PlacementTarget=b,Placement=PlacementMode.Bottom};
                for(int i=0;i<names.Length;i++){
                    int choice=i;
                    var item=new MenuItem{Header=names[i],IsChecked=i==index};
                    item.Click+=(_,_)=>{choose(choice);dirty=true;Build();};ctx.Items.Add(item);
                }
                ctx.IsOpen=true;
            };
            var row=Split(1,Txt(label,13,ink,true),b,6);row.Margin=M(0,0,0,8);select.Children.Add(row);
        }
        Choices(T("Position","Position"),draft.French?["Haut gauche","Haut droit","Bas gauche","Bas droit"]:
            ["Top left","Top right","Bottom left","Bottom right"],o.Corner,i=>o.Corner=i);
        Choices(T("Accent","Couleur"),draft.French?["Ambre","Menthe","Bleu","Violet","Blanc"]:
            ["Amber","Mint","Blue","Violet","White"],o.Color,i=>o.Color=i);
        Choices(T("Show / hide","Afficher / masquer"),[T("Disabled","Désactivé"),..Enumerable.Range(6,6).Select(i=>"Ctrl + Shift + F"+i)],
            o.Shortcut==0?0:o.Shortcut-5,i=>o.Shortcut=i==0?0:i+5);
        void Slide(string title,int min,int max,int step,int start,string unit,Action<int> change){
            var b=Txt(start+unit,12.5,gold,true);
            var s=new Slider{Minimum=min,Maximum=max,Value=start,TickFrequency=step,IsSnapToTickEnabled=true,
                IsMoveToPointEnabled=true,Margin=M(0,2,0,7),Foreground=accent};
            AutomationProperties.SetName(s,title);
            s.ValueChanged+=(_,_)=>{int v=(int)s.Value;change(v);b.Text=v+unit;Changed();Paint();};
            select.Children.Add(Split(1,Txt(title,12.5,ink,true),b));select.Children.Add(s);
        }
        Slide(T("Panel opacity","Opacité du panneau"),15,100,5,o.Opacity,"%",i=>o.Opacity=i);
        Slide(T("Size","Taille"),60,200,5,o.Scale,"%",i=>o.Scale=i);
        Slide(T("Edge inset","Marge"),0,200,4,o.Inset," px",i=>o.Inset=i);
        select.Children.Add(Txt(T("The shortcut works while MW2 is in front. Use windowed or borderless mode.",
            "Le raccourci fonctionne si MW2 est au premier plan. Utilisez le mode fenêtré ou sans bordure."),12,mute,false,M(0,6)));
        Paint();
        panel.Children.Add(Split(.52,Join(false,preview,main),Box(select,this.panel,14),12));
        panel.Children.Add(Txt(T("Enable live, then save. A dash means no reliable reading yet. Preview fits this window.",
            "Activez le mode direct puis enregistrez. Un tiret indique une mesure indisponible."),12.5,mute,false,M(0,9)));
        return panel;
    }
}
