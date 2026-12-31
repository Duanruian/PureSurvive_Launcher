const {chromium}=require('playwright-core');
(async()=>{const b=await chromium.launch({channel:'msedge'});try{
const p=await b.newPage({viewport:{width:1080,height:720},deviceScaleFactor:1.5,reducedMotion:'reduce'});
await p.route('**/*',r=>{const file=new URL(r.request().url()).pathname;return file==='/'||/^\/assets\/[\w-]+\.(js|css)$/.test(file)?r.fulfill({path:'dist'+(file==='/'?'/index.html':file)}):r.abort()});
await p.goto('http://localhost/');await p.addStyleTag({content:`#world{display:none}body{background:radial-gradient(ellipse at 95% 110%,#ffca81 0%,#ff9379 24%,transparent 46%),radial-gradient(ellipse at 92% 0%,#aedfff,transparent 55%),linear-gradient(130deg,#655bee,#153478 65%,#503b9b)}*{transition:none!important;caret-color:transparent}`});
const click=s=>p.locator(s).evaluate(el=>el.click()),shot=(n,full=false)=> (full?p:p.locator('dialog')).screenshot({path:`promo/${n}.png`,animations:'disabled'});
await shot('login');await click('#dismiss');await shot('home',true);await click('#mods');await shot('mods');await click('#jei');await shot('jei');await click('#iris');await shot('iris');await click('.primary');await click('#settings');await shot('ram');await p.selectOption('select','8');await shot('eight');await click('#dismiss');await click('#guard');await shot('guard');await click('#dismiss');await shot('ready',true);
}finally{await b.close()}})();
