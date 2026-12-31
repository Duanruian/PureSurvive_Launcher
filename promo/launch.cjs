const {encode,c,g,txt,box,glow,ease,clamp,cube}=require('./render.cjs'),{loadImage}=require('@napi-rs/canvas');
const images={};
function card(key,x,y,w,r=38){const im=images[key],h=w*im.height/im.width;g.save();g.translate(x,y);g.shadowColor='#0005';g.shadowBlur=42;g.shadowOffsetY=18;box(-w/2,-h/2,w,h,r,'#182032');g.shadowColor='transparent';g.clip();g.drawImage(im,-w/2,-h/2,w,h);g.restore()}
function frame(t){const cuts=[0,4,8,12,16,20,26,30,36],i=cuts.findIndex(x=>x>t)-1,u=t-cuts[i],left=cuts[i+1]-t,k=ease(u/.95),light=i===1||i===3||i===5||i===6,ink=light?'#101221':'#ffffff',hint=light?'#485475':'#c2cced',accent=light?'#4657dc':'#ffb549';
g.fillStyle=light?'#fafaff':'#060711';g.fillRect(0,0,1920,1080);box(0,0,1920,1080,0,glow(1350+90*Math.sin(t),600,1050,light?'#a5bdff88':'#433db291'));box(0,0,1920,1080,0,glow(1700,980,670,light?'#ffddba99':'#fb80644a'));
g.save();g.translate(0,55*(1-k));
function copy(label,a,b,detail){txt(label,154,310,36,accent,'left');txt(a,150,448,86,ink,'left');g.globalAlpha=ease((u-.28)/.75);txt(b,150,562+40*(1-g.globalAlpha),86,ink,'left');g.globalAlpha=ease((u-.58)/.8);txt(detail,155,714,36,hint,'left');g.globalAlpha=1}
if(i===0){txt('PureSurvive  订制启动器',960,135,80);card('home',960,628+210*(1-k),1090+65*k+16*u)}
if(i===1){copy('统一通行证','登录一次，','开始生存。','密码不会保存在本机。');card('login',1370,540,680+10*u)}
if(i===2){copy('6 款可选辅助模组','查配方，','开光影。','JEI  ·  Iris Shaders  ·  Sodium');let w=660+6*u;card(u<1.05?'mods':u<2.35?'jei':'iris',1360,540,w,44);for(let [a,y] of [[1.05,240],[2.35,682]]){let p=(u-a)*1.8;if(p>=0&&p<1){g.strokeStyle=`rgba(255,160,20,${1-p})`;g.lineWidth=5;g.beginPath();g.arc(1360+238*w/630,540+(y-429)*w/630,32+55*p,0,Math.PI*2);g.stroke()}}}
if(i===3){copy('启动器设置','分配多少内存，','由你决定。','最大内存可选 2 至 16 GB');card(u<1.65?'ram':'eight',1390,540,690+9*u)}
if(i===4){copy('启动前校验','进入世界前，','先核对文件。','检查游戏文件、模组和光影包。');card('guard',1360,540,730+10*u)}
if(i===5){let z=ease(u/2.3);card('ready',960,515,1050+75*z,32);txt('PureSurvive  订制启动器   ·   预计 2027 年启用',960,976,46,ink)}
if(i===6){cube(960,295,1+.07*u);txt('你来搭屋顶，',960,528,108,ink);g.globalAlpha=ease(u-.65);txt('我去找木头。',960,676,108,accent);txt('PureSurvive   /   Minecraft 纯净生存服务器',960,852,40,hint)}
if(i===7){txt('PureSurvive',960,228,114);txt('Minecraft 纯净生存服务器',960,354,43,hint);for(let [y,l,v] of [[563,'服务器地址','36.140.129.55:25565'],[735,'QQ 群','862364257']]){txt(l,580,y,44,hint,'right');txt(v,680,y,76,'white','left')}txt('加入 QQ 群，一起玩生存。',960,932,39,accent)}
g.restore();g.globalAlpha=1-Math.min(clamp(u/.24),clamp(left/.34));box(0,0,1920,1080,0,'#060711');g.globalAlpha=1}
(async()=>{for(const n of 'home login mods jei iris ram eight guard ready'.split(' '))images[n]=await loadImage(`promo/${n}.png`);const f=encode(36,'PureSurvive-Launcher-Server.mp4');for(let i=0;i<1080;i++){frame(i/30);if(!f.stdin.write(c.data()))await require('events').once(f.stdin,'drain')}f.stdin.end()})();
