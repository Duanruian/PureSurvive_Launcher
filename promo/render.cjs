const {createCanvas,GlobalFonts}=require('@napi-rs/canvas'),{spawn}=require('child_process');
GlobalFonts.registerFromPath('C:/Windows/Fonts/msyhbd.ttc','CN');
const c=createCanvas(1920,1080),g=c.getContext('2d'),pi=Math.PI;
function score(seconds){const audio=Buffer.alloc(seconds*44100*2);
for(let i=0;i<audio.length/2;i++){
 let t=i/44100,v=0;
 for(let [j,ch] of [[0,[38,57,64,66,73]],[4,[35,54,62,69,76]],[8,[31,55,62,71,78]],[12,[33,57,64,71,73]],[16,[35,54,62,66,76]],[20,[38,57,64,66,73]],[26,[31,55,62,71,78]],[30,[38,57,64,69,76]]]){
 let a=t-j;if(a<0||a>6)continue;
 ch.forEach((m,k)=>{let x=a-[0,.02,.5,1.5,2.75][k];if(x<0)return;let p=2*pi*440*2**((m-69)/12)*x;v+=(1-Math.exp(-x*(k?70:4)))*Math.exp(-x*(k?.92:.62))*(Math.sin(p)+.35*Math.sin(1.003*p)+.15*Math.sin(2*p))*Math.min(1,6-a)})
 }audio.writeInt16LE(Math.round(28000*Math.tanh(.24*v)),i*2)
}
require('fs').writeFileSync('promo/theme.raw',audio)}
function encode(seconds,out){score(seconds);return spawn('ffmpeg',`-loglevel error -y -f rawvideo -pix_fmt rgba -s 1920x1080 -r 30 -i pipe:0 -f s16le -ar 44100 -ac 1 -i promo/theme.raw -c:v libx264 -preset veryfast -crf 16 -pix_fmt yuv420p -c:a aac -movflags +faststart ${out}`.split(' '),{stdio:['pipe','inherit','inherit']})}
const clamp=x=>Math.min(1,Math.max(0,x)),ease=x=>1-(1-clamp(x))**4;
function txt(s,x,y,z,col='white',align='center'){g.fillStyle=col;g.font=`bold ${z}px "Segoe UI", CN`;g.textAlign=align;g.textBaseline='middle';g.fillText(s,x,y)}
function box(x,y,w,h,r,col){g.fillStyle=col;g.beginPath();g.roundRect(x,y,w,h,r);g.fill()}
function glow(x,y,r,col){let l=g.createRadialGradient(x,y,0,x,y,r);l.addColorStop(0,col);l.addColorStop(1,col.slice(0,7)+'00');return l}
function cube(x,y,s){g.save();g.translate(x,y);g.scale(s,s);for(let [a,b,p] of [['#fff','#9be6ff',[0,-100,94,-49,0,2,-94,-49]],['#c5efff','#446ad6',[-94,-44,-3,7,-3,110,-94,58]],['#849aff','#343177',[3,7,94,-44,94,58,3,110]]]){let l=g.createLinearGradient(0,p[1],0,p[5]);l.addColorStop(0,a);l.addColorStop(1,b);g.fillStyle=l;g.beginPath();for(let i=0;i<8;i+=2)g.lineTo(p[i],p[i+1]);g.fill()}g.restore()}
function frame(t){let start=[0,4,8,12,16,20].filter(x=>x<=t).pop(),u=t-start,d=start===20?6:4,light=start===4||start===16,ink=light?'#12131a':'white',sub=light?'#515971':'#b2c7ef';
 g.fillStyle=light?'#fafafa':'#030409';g.fillRect(0,0,1920,1080);box(0,0,1920,1080,0,glow(780+100*u,900,990,light?'#a5bbff66':'#263e8faa'));
 g.save();g.translate(960,540+80*(1-ease(u)));let s=.94+.06*ease(u)+.012*u;g.scale(s,s);
 if(start===0){cube(0,-155,1+.05*u);txt('PureSurvive',0,65,154);txt('Minecraft   /   纯净生存服务器',0,215,42,sub)}
 if(start===4){txt('从第一块木头，',0,-86,112,ink);g.globalAlpha=ease(u-.68);txt('到我们的家。',0,78+50*(1-g.globalAlpha),124,'#425ed4')}
 if(start===8||start===12){let z=start===12?1.75+.06*u:1;g.scale(z,z);if(start===12)g.translate(-225,-245);g.shadowColor='#0009';g.shadowBlur=50;box(-700,-390,1400,780,38,'#182034');g.shadowBlur=0;g.save();g.clip();box(-700,-390,1400,780,0,glow(400,80,800,'#516eeaff'));box(-700,-390,1400,780,0,glow(610,-320,650,'#77efffcc'));cube(410,-40,1.65+.05*Math.sin(t*2));g.restore();box(-700,-390,330,780,38,'#101525df');cube(-640,-315,.25);txt('PureSurvive',-515,-315,30);box(-680,-220,290,82,18,'#ffffff20');txt('纯净生存',-535,-180,27);txt('启动器设置',-535,250,23,sub);txt('点击登录',-535,320,25);txt('Minecraft 26.3    /    Fabric',-300,-125,24,'white','left');txt('PureSurvive',-300,-22,83,'white','left');txt('纯净生存    36.140.129.55:25565',-300,75,26,'white','left');box(-335,230,1000,125,28,'#0c1235bd');txt('辅助模组',-210,290,28);txt('启动前校验',190,290,25,sub);box(355,249,285,86,22,start===12&&u>2?'#b4f6de':'white');txt('启动游戏',497,290,32,'#15182a');if(start===12){box(-335,230-175*ease(u),290,168*ease(u),22,'#101731');g.globalAlpha=ease(u-.4);txt('Sodium     ✓',-190,105,27);txt('Iris            ✓',-190,175,27);g.globalAlpha=1}}
 if(start===16){txt('PureSurvive  订制启动器',0,-214,50,ink);txt('2027',0,-5,300,'#3254c0');txt('预计 2027 年启用',0,220,52,ink)}
 if(start===20){cube(0,-325,.62);txt('一起，建个家。',0,-145,96);txt('PureSurvive   /   Minecraft 纯净生存',0,-22,36,sub);for(let [y,a,b] of [[135,'服务器地址','36.140.129.55:25565'],[260,'QQ 群','862364257']]){txt(a,-275,y,38,sub,'right');txt(b,-190,y,62,'white','left')}}
 g.restore();g.globalAlpha=1-Math.min(clamp(u/.35),clamp((d-u)/.42));box(0,0,1920,1080,0,'#030409');g.globalAlpha=1;
}
module.exports={encode,c,g,txt,box,glow,ease,clamp,cube};
if(require.main===module)(async()=>{const f=encode(26,'PureSurvive.mp4');for(let i=0;i<780;i++){frame(i/30);if(!f.stdin.write(c.data()))await require('events').once(f.stdin,'drain')}f.stdin.end()})();
