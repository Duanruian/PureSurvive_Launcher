"""Windows helper. All downloads including mirrors are checked against upstream digests."""
import hashlib, json, os, re, shutil, ssl, subprocess, sys, tempfile, zipfile
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from urllib.request import Request, urlopen
from urllib.parse import urlsplit
from minecraft_launcher_lib import command, forge
from minecraft_launcher_lib._helper import parse_rule_list

TLS = ssl.create_default_context()
ROOT = Path.cwd()
BM = 'https://bmclapi2.bangbang93.com'
REPO = 'Duanruian/Hope_and_despair'
BASE = f'https://github.com/{REPO}/releases/download/'
PIN = [BASE+'v19.4.159/PureSurvive-19.4.159.mrpack','1106d05b752778c8c2c96f2083a87a1f3da80d573fc4b8fb28dd9dee21cce494']
MC = '1.20.1'
FORGE = '1.20.1-47.4.13'
JRE = 'OpenJDK17U-jre_x64_windows_hotspot_17.0.21.1_2.zip'

def status(text):
    print(text, flush=True)

def sources(url):
    yield url
    u = urlsplit(url)
    if u.hostname == 'github.com':
        for proxy in ['https://gh-proxy.com/', 'https://ghfast.top/']:
            yield proxy + url
    elif u.hostname == 'cdn.modrinth.com':
        yield 'https://mod.mcimirror.top' + u.path
    elif u.hostname in ('maven.minecraftforge.net', 'libraries.minecraft.net'):
        yield BM + '/maven' + u.path
    elif u.hostname == 'resources.download.minecraft.net':
        yield BM + '/assets' + u.path
    elif u.hostname in ('piston-meta.mojang.com','piston-data.mojang.com','launchermeta.mojang.com'):
        yield BM + u.path

def get(url):
    return urlopen(Request(url, headers={'User-Agent':'PureSurvive-Launcher/1'}),context=TLS,timeout=15)

def valid(path,digest):
    algorithm = {40:'sha1',64:'sha256',128:'sha512'}[len(digest)]
    if path.is_file():
        with path.open('rb') as f:
            return hashlib.file_digest(f,algorithm).hexdigest()==digest

def fetch(path,url,digest):
    if valid(path,digest): return path
    path.parent.mkdir(parents=True,exist_ok=True)
    for source in sources(url):
        tmp = None
        try:
            with get(source) as response, tempfile.NamedTemporaryFile(dir=path.parent,delete=False) as out:
                tmp = Path(out.name)
                shutil.copyfileobj(response,out)
            if not valid(tmp,digest): raise ValueError('文件哈希不匹配')
            tmp.replace(path)
            return path
        except Exception as exc:
            reason = str(exc)
        finally:
            if tmp: tmp.unlink(missing_ok=True)
    raise RuntimeError(f'下载失败 {path.name}: {reason}')

def batch(label,items,threads=16):
    if not 1 <= threads <= 512: raise ValueError('下载线程数应为 1–512')
    if not items: return
    status(label+' 0%')
    with ThreadPoolExecutor(min(threads,len(items))) as pool:
        jobs=[pool.submit(fetch,*args) for args in items]
        for i,job in enumerate(as_completed(jobs),1):
            job.result()
            if i*100//len(items) != (i-1)*100//len(items): status(f'{label} {i*100//len(items)}%')

def release():
    cache = ROOT/'release.json'
    try:
        with get(f'https://api.github.com/repos/{REPO}/releases/latest') as response:
            asset = next(a for a in json.load(response)['assets'] if a['name'].lower().endswith('.mrpack'))
        url,digest = asset['browser_download_url'],asset['digest'].removeprefix('sha256:')
        if not url.startswith(BASE) or not re.fullmatch('[a-f0-9]{64}',digest): raise ValueError()
    except Exception:
        status('使用已知发行版')
        url,digest = json.loads(cache.read_text()) if cache.exists() else PIN
    pack = fetch(ROOT/'hope.mrpack',url,digest)
    cache.write_text(json.dumps([url,digest]))
    return pack,digest

def safe(game,name):
    if not name or any(x in name for x in ['\\',':','\0']) or any(not x or x.endswith((' ','.')) or os.path.isreserved(x) for x in name.split('/')):
        raise ValueError('整合包路径无效')
    path = game/name
    if not path.resolve().is_relative_to(game.resolve()): raise ValueError('整合包路径越界')
    return path

def install_pack(pack,digest,threads=16):
    game = ROOT/'instances'/digest
    game.mkdir(parents=True,exist_ok=True)
    with zipfile.ZipFile(pack) as z:
        index = json.loads(z.read('modrinth.index.json'))
        deps = index['dependencies']
        if deps.get('minecraft')!=MC or MC+'-'+deps.get('forge','')!=FORGE:
            raise ValueError('新版整合包需要更新 Minecraft 或 Forge，请升级启动器')
        files=[]
        for item in index['files']:
            if item.get('env',{}).get('client')=='unsupported': continue
            url = next(u for u in item['downloads'] if u.startswith('https://cdn.modrinth.com/'))
            files.append((safe(game,item['path']),url,item['hashes']['sha512']))
        for prefix in ('overrides/','client-overrides/'):
            for entry in z.infolist():
                if entry.is_dir() or not entry.filename.startswith(prefix): continue
                target = safe(game,entry.filename[len(prefix):])
                if not target.exists() or target.suffix.lower()=='.jar':
                    target.parent.mkdir(parents=True,exist_ok=True)
                    target.write_bytes(z.read(entry))
    batch('整合包模组',files,threads)
    return game

def runtime(custom_java=None,threads=16):
    status('Java 17')
    if custom_java:
        java=Path(custom_java)
    else:
        archive=fetch(ROOT/'java17.zip','https://github.com/adoptium/temurin17-binaries/releases/download/jdk-17.0.21.1%2B2/'+JRE,'739d8f2fd286dc2736d55cc8c9260980baefd275ad48cda242335bb0f08e0795')
        with zipfile.ZipFile(archive) as z: z.extractall(ROOT/'jre')
        java=next((ROOT/'jre').glob('*/bin/java.exe'))
    agent=fetch(ROOT/'agent.jar',BM+'/mirrors/authlib-injector/artifact/56/authlib-injector-1.2.8.jar','9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10')
    status('安装 Forge')
    installer=fetch(ROOT/'forge.jar',f'https://maven.minecraftforge.net/net/minecraftforge/forge/{FORGE}/forge-{FORGE}-installer.jar','790949ee0cb4671175a806befa370d69008b4b4e')
    sha='1b7bc59c96a8f0461b9adc15cbe7d3985b2d6004'
    vanilla=ROOT/'versions'/MC
    mc=json.loads(fetch(vanilla/(MC+'.json'),f'https://piston-meta.mojang.com/v1/packages/{sha}/{MC}.json',sha).read_bytes())
    with zipfile.ZipFile(installer) as z:
        profile=json.loads(z.read('install_profile.json'))
        version=json.loads(z.read('version.json'))
        vid=version['id']
        vdir=ROOT/'versions'/vid
        vdir.mkdir(exist_ok=True)
        (vdir/(vid+'.json')).write_bytes(z.read('version.json'))
        patch=ROOT/'client.lzma'
        patch.write_bytes(z.read('data/client.lzma'))
        libs={}
        for lib in mc['libraries']+profile['libraries']+version['libraries']:
            if 'rules' in lib and not parse_rule_list(lib['rules'],{}): continue
            a=lib['downloads']['artifact']
            path=ROOT/'libraries'/a['path']
            if a['url']: libs[path]=(path,a['url'],a['sha1'])
            elif 'maven/'+a['path'] in z.namelist():
                path.parent.mkdir(parents=True,exist_ok=True)
                path.write_bytes(z.read('maven/'+a['path']))
    batch('游戏依赖',list(libs.values()),threads)
    client=mc['downloads']['client']
    jar=fetch(vanilla/(MC+'.jar'),client['url'],client['sha1'])
    shutil.copyfile(jar,vdir/(vid+'.jar'))
    patched=ROOT/'libraries/net/minecraftforge/forge'/FORGE/f'forge-{FORGE}-client.jar'
    expected=profile['data']['PATCHED_SHA']['client'].strip("'")
    if not valid(patched,expected):
        patched.unlink(missing_ok=True)
        status('Forge 补丁')
        mappings=mc['downloads']['client_mappings']
        target=Path(forge.get_library_path(profile['data']['MOJMAPS']['client'][1:-1],str(ROOT)))
        fetch(target,mappings['url'],mappings['sha1'])
        profile['processors']=[p for p in profile['processors'] if 'DOWNLOAD_MOJMAPS' not in p['args']]
        sys.stdout.flush()
        output=os.dup(1)
        try:
            os.dup2(2,1)
            forge.forge_processors(profile,str(ROOT),str(patch),str(installer),{},str(java))
        finally:
            os.dup2(output,1)
            os.close(output)
    if not valid(patched,expected):
        patched.unlink(missing_ok=True)
        raise RuntimeError('Forge 补丁失败，查看 hope.log')
    a=mc['assetIndex']
    objects=json.loads(fetch(ROOT/'assets/indexes'/(a['id']+'.json'),a['url'],a['sha1']).read_bytes())['objects']
    batch('游戏资源',[(ROOT/'assets/objects'/h[:2]/h,f'https://resources.download.minecraft.net/{h[:2]}/{h}',h) for h in {v['hash'] for v in objects.values()}],threads)
    return java,agent,vid

def main():
    status('检查 GitHub 发行版')
    options={} if '--install-only' in sys.argv else json.loads(sys.stdin.buffer.readline())
    threads=options.get('threads',16)
    game=install_pack(*release(),threads=threads)
    java,agent,vid=runtime(options.get('java'),threads)
    if '--install-only' in sys.argv: return
    options.update(gameDirectory=str(game),executablePath=str(java),jvmArguments=[f"-Xmx{options['ram']}G",f"-javaagent:{agent}={options['auth']}"])
    cmd=command.get_minecraft_command(vid,ROOT,options)
    status('游戏运行中')
    if subprocess.call(cmd,cwd=game,stdout=sys.stderr,stderr=sys.stderr): raise RuntimeError('游戏异常退出，请检查实例 logs/latest.log')

if __name__=='__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    with open('hope.log','ab',buffering=0) as log:
        os.dup2(log.fileno(),2)
        try: main()
        except Exception as exc:
            status('错误：'+str(exc))
            raise
