import "./cubes.js";
import { setupPeer } from "./peer.js";
import movie from "./dingzhi.mp4";
import {
  createIcons,
  createElement,
  Coffee,
  FolderOpen,
  MemoryStick,
  Download,
  RefreshCw,
  ArrowUpRight,
  Network,
  ChevronRight,
  ChevronUp,
  Settings,
  UserRound,
  Minus,
  Square,
  X,
  Box,
  Layers3,
  Copy,
  Blocks,
  ShieldCheck,
  Play,
} from "lucide";
createIcons({
  icons: {
    Network,
    ChevronRight,
    ChevronUp,
    Settings,
    UserRound,
    Minus,
    Square,
    X,
    Box,
    Layers3,
    Copy,
    Blocks,
    ShieldCheck,
    Play,
  },
});
const $ = (q) => document.querySelector(q),
  dialog = $("dialog"),
  app = window.__TAURI__,
  win = app?.window.getCurrentWindow();
let timer,
  name = "",
  busy = false;
// Keep feedback visible after a short click, including keyboard activation.
document.addEventListener(
  "click",
  (e) => {
    const button = e.target.closest("button");
    if (!button || button.disabled) return;
    if (
      button.classList.contains("pressed") &&
      button.matches(
        "#play,#register,#openDir,#updateLauncher,[data-action],form button",
      )
    ) {
      e.preventDefault();
      e.stopImmediatePropagation();
      return;
    }
    button.classList.add("pressed");
    setTimeout(() => button.classList.remove("pressed"), 350);
  },
  true,
);
async function pending(button, label, task) {
  if (button.disabled) return;
  const content = [...button.childNodes];
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  button.textContent = label;
  try {
    await task();
  } finally {
    button.replaceChildren(...content);
    button.removeAttribute("aria-busy");
    button.disabled = false;
  }
}
function toast(text) {
  clearTimeout(timer);
  $("output").hidden = false;
  $("output").textContent = text;
  timer = setTimeout(() => ($("output").hidden = true), 4200);
}
function show(title, body) {
  $("article").innerHTML = `<h2>${title}</h2>${body}`;
  dialog.showModal();
}
$("#dismiss").onclick = () => dialog.close();
dialog.onclose = () => {
  document.body.classList.remove("welcome");
  $("article").replaceChildren();
};
for (let [id, method] of Object.entries({
  min: "minimize",
  max: "toggleMaximize",
  close: "close",
}))
  $("#" + id).onclick = () =>
    win ? win[method]() : toast("窗口控制仅在桌面版可用");
$("#server").onclick = async () => {
  try {
    await navigator.clipboard.writeText("36.140.129.55:25565");
    toast("已复制服务器地址");
  } catch {
    toast("复制失败，请检查剪贴板权限");
  }
};
let hope = false;
function selectPack(next) {
  if (busy) return toast("游戏运行或安装期间无法切换");
  hope = next;
  document.body.classList.toggle("hope", hope);
  $("#pure").classList.toggle("active", !hope);
  $("#hope").classList.toggle("active", hope);
  $("h1").textContent = hope ? "Hope and Despair" : "PureSurvive";
  $(".chips span").lastChild.textContent = hope
    ? "Minecraft 1.20.1"
    : "Minecraft 26.3";
  $(".chips span:last-child").lastChild.textContent = hope
    ? "Forge 47.4.13"
    : "Fabric";
  $(".subtitle").firstChild.textContent = hope
    ? "生存整合包 · 单人 / P2P 联机"
    : "纯净生存";
}
$("#hope").onclick = () => selectPack(true);
setupPeer({ app, show, toast, toastDesktop, playerName: () => name });
$("#pure").onclick = () =>
  hope
    ? selectPack(false)
    : show(
        "PureSurvive",
        '<p>纯净生存 · Minecraft Java 26.3</p><p>Fabric Loader 0.20.1 · Java 25<br>36.140.129.55:25565</p><button class="primary">配置辅助模组</button>',
      ) || ($(".primary").onclick = mods);
const catalog = {
  jei: ["JEI", "物品与合成配方"],
  jade: ["Jade", "方块与实体信息"],
  "xaeros-minimap": ["Xaero’s Minimap", "小地图与路径点"],
  appleskin: ["AppleSkin", "食物与饱和度"],
  sodium: ["Sodium", "渲染性能优化"],
  iris: ["Iris Shaders", "含 Complementary Reimagined 光影包"],
};
let enabled = new Set(
  JSON.parse(localStorage.mods || '["sodium"]').filter((id) => catalog[id]),
);
function count() {
  $("#count").textContent = `已启用 ${enabled.size} / 6`;
}
count();
function mods() {
  if (busy) return toast("游戏运行或安装期间无法修改");
  show(
    "辅助模组",
    "<p>Fabric API 自动安装。启用 Iris 时会同时启用 Sodium，光影可在游戏视频设置中选择。</p>" +
      Object.entries(catalog)
        .map(
          ([id, [title, desc]]) =>
            `<label><span>${title}<sub>${desc}</sub></span><input type="checkbox" id="${id}" ${enabled.has(id) ? "checked" : ""}></label>`,
        )
        .join("") +
      '<button class="primary">保存选择</button>',
  );
  const sync = () => {
    if ($("#iris").checked) $("#sodium").checked = true;
    $("#sodium").disabled = $("#iris").checked;
  };
  sync();
  $("#iris").onchange = sync;
  $(".primary").onclick = () => {
    enabled = new Set(Object.keys(catalog).filter((id) => $("#" + id).checked));
    localStorage.mods = JSON.stringify([...enabled]);
    count();
    dialog.close();
  };
}
$("#mods").onclick = mods;
$("#guard").onclick = () =>
  hope
    ? show(
        "整合包校验",
        "<p>优先从 GitHub Releases 下载，失败时尝试镜像。安装前核对整合包 SHA-256 和清单文件 SHA-512。每个发行包使用独立存档目录。</p>",
      )
    : show(
        "启动前校验",
        "<p>启动器会核对游戏文件、Fabric、Java 压缩包、辅助模组与光影包的哈希。发现额外模组或被修改的模组将阻止启动。</p><p>本地检查仅覆盖此启动器管理的文件，游戏内违规行为需由服务器检测。</p>",
      );
let updateInfo,
  updating = false,
  downloading = false;
function renderUpdate() {
  const button = $("#updateLauncher");
  if (!button) return;
  button.disabled = updating;
  button.setAttribute("aria-busy", String(updating));
  button.textContent = updating
    ? downloading
      ? "正在下载…"
      : "正在检查…"
    : updateInfo?.newer
      ? updateInfo.installer
        ? `下载并安装 v${updateInfo.latest}`
        : `下载启动器 v${updateInfo.latest}`
      : "检查启动器更新";
  $("#updateInfo").textContent = updateInfo
    ? `当前 v${updateInfo.current} · ${updateInfo.newer ? "有新版本" : "已是最新版"}`
    : "更新来源：GitHub · PureSurvive_Launcher";
}
async function checkUpdate(auto = false) {
  if (!app) return auto ? undefined : toastDesktop();
  if (updating) return;
  const requested = !auto && updateInfo?.newer ? updateInfo.latest : "";
  updating = true;
  downloading = !!requested;
  renderUpdate();
  try {
    updateInfo = await app.core.invoke("launcher_update", { requested });
    $("#settings").classList.toggle("has-update", updateInfo.newer);
    if (requested && updateInfo.installing)
      toast(
        `更新包已校验，正在安装 v${updateInfo.latest}，启动器即将退出并自动重新打开`,
      );
    else if (requested)
      alert(
        "更新包已校验，下载目录已打开。请退出启动器，运行新版安装包或解压后运行 PureSurvive.exe。",
      );
    else if (auto && updateInfo.newer)
      toast(
        `启动器 v${updateInfo.latest} 已发布，请在设置中${updateInfo.installer ? "下载并安装" : "下载"}`,
      );
  } catch (e) {
    updateInfo = null;
    if (!auto) alert(`更新失败：${e}`);
  } finally {
    updating = false;
    renderUpdate();
  }
}
checkUpdate(true);
const memoryKey = () => (hope ? "hopeRam" : "pureRam");
function downloadThreads() {
  const n = Number(localStorage.downloadThreads);
  return Number.isInteger(n) && n >= 1 && n <= 512 ? n : 16;
}
function memory() {
  const value = Number(localStorage[memoryKey()] || localStorage.ram);
  return Number.isInteger(value) && value >= 2 && value <= 16
    ? value
    : hope
      ? 6
      : 4;
}
$("#settings").onclick = () => {
  show(
    "启动器设置",
    `<div id="prefs">
      <div class="packName">${hope ? "Hope and Despair · Forge" : "PureSurvive · Fabric"} · 设置自动保存</div>
      <div class="pane memory"><label for="ram"><span id="memoryTitle">最大内存</span><strong id="ramValue"></strong></label>
        <input type="range" id="ram" min="2" max="16" step="1" value="${memory()}">
        <div class="limits"><span>2 GB</span><span>建议 ${hope ? "6–8" : "4–6"} GB</span><span>16 GB</span></div></div>
      <div class="pane memory"><label for="threads"><span id="threadTitle">下载线程数</span><strong id="threadsValue"></strong></label>
        <input type="range" id="threads" min="1" max="512" step="1" value="${downloadThreads()}" aria-describedby="threadHint">
        <div class="limits"><span>1</span><span id="threadHint"></span><span>512</span></div></div>
      <div class="pane">
        <div class="preference"><div><strong id="javaTitle">Java ${hope ? 17 : 25}</strong><small id="javaPath">自动管理</small></div><button class="reset" data-action="resetJava" hidden>恢复默认</button><button class="pill" data-action="java">选择文件</button></div>
        <div class="preference"><div><strong id="directoryTitle">游戏目录</strong><small id="directoryPath">默认目录</small></div><button class="reset" data-action="resetDirectory" hidden>恢复默认</button><button class="pill" data-action="directory">选择目录</button></div>
        ${hope ? "" : `<label>启动时进入主菜单（联机）<input id="menu" type="checkbox" ${localStorage.menu === "1" ? "checked" : ""}></label>`}
        ${hope ? "" : `<label title="通过 ESOV1 2.0 加密容器与写回覆盖层保护游戏文件；仅在 PureSurvive（Fabric）生效">ESOV1 2.0 反修改<input id="antitamper" type="checkbox"></label>`}
      </div>
      ${hope ? "" : `<div class="pane preference"><div><strong>v3 测试领取令牌</strong><small>仅保存在本次进程内存，不写入配置或 localStorage；退出登录/清除即丢弃</small><input id="v3Token" type="password" autocomplete="off" spellcheck="false" placeholder="管理员签发的单次测试领取令牌"></div><button class="pill" id="v3Save">保存</button><button class="reset" id="v3Clear" hidden>清除</button></div>`}
      <div class="pathNote"><span>切换目录不会迁移存档</span><button id="openDir">打开游戏目录</button></div>
      <div class="pane preference"><div><strong id="updateTitle">启动器更新</strong><small id="updateInfo"></small></div><button class="pill" id="updateLauncher"></button></div>
      <p id="prefsError" role="alert"></p>
    </div>`,
  );
  for (const [id, icon] of Object.entries({
    memoryTitle: MemoryStick,
    threadTitle: Download,
    javaTitle: Coffee,
    directoryTitle: FolderOpen,
    updateTitle: RefreshCw,
  }))
    $("#" + id).prepend(createElement(icon));
  function slider(id, key, unit) {
    const field = $("#" + id);
    function paint() {
      const label = field.value + unit;
      $("#" + id + "Value").textContent = label;
      field.style.setProperty(
        "--fill",
        `${((field.value - field.min) * 100) / (field.max - field.min)}%`,
      );
      field.setAttribute("aria-valuetext", label);
      if (id === "threads")
        $("#threadHint").textContent =
          field.value > 64
            ? "高并发可能引发限流"
            : busy
              ? "下次启动生效"
              : "两款共用 · 建议 8–32";
    }
    field.oninput = () => {
      localStorage[key] = field.value;
      paint();
    };
    paint();
  }
  slider("ram", memoryKey(), " GB");
  slider("threads", "downloadThreads", " 线程");
  const panel = $("#prefs");
  const buttons = panel.querySelectorAll("[data-action]");
  async function paths(action) {
    if (!app) return action === "read" ? undefined : toastDesktop();
    buttons.forEach((b) => (b.disabled = true));
    $("#prefsError").textContent = "";
    try {
      const p = await app.core.invoke("preferences", { hope, action });
      if (!panel.isConnected) return;
      for (const [id, value] of [
        ["javaPath", p.java || "自动下载与管理"],
        ["directoryPath", p.directory],
      ]) {
        const el = $("#" + id);
        el.textContent = el.title = value;
      }
      if (!hope && $("#antitamper")) {
        $("#antitamper").checked = !!p.antitamper;
        if (p.antitamper && p.antitamperContainer) {
          $("#directoryPath").textContent =
            $("#directoryPath").title = p.antitamperContainer;
        }
      }
      $('[data-action="resetJava"]').hidden = !p.java;
      $('[data-action="resetDirectory"]').hidden = !p.custom;
    } catch (e) {
      if (panel.isConnected) $("#prefsError").textContent = String(e);
    } finally {
      buttons.forEach((b) => (b.disabled = busy));
    }
  }
  buttons.forEach(
    (b) =>
      (b.onclick = () => pending(b, "处理中…", () => paths(b.dataset.action))),
  );
  paths("read");
  renderUpdate();
  $("#updateLauncher").onclick = () => checkUpdate();
  if (!hope)
    $("#menu").onchange = (e) =>
      (localStorage.menu = e.target.checked ? "1" : "0");
  if (!hope) {
    const antitamper = $("#antitamper");
    antitamper.onchange = async () => {
      const wanted = antitamper.checked;
      antitamper.disabled = true;
      $("#prefsError").textContent = "";
      try {
        if (!app) throw new Error("请在 Tauri 桌面版中使用此功能");
        const p = await app.core.invoke("preferences", {
          hope,
          action: "antitamper",
          antitamper: wanted,
        });
        if (!panel.isConnected) return;
        antitamper.checked = !!p.antitamper;
        $("#directoryPath").textContent =
          $("#directoryPath").title =
            p.antitamper && p.antitamperContainer
              ? p.antitamperContainer
              : p.directory;
        toast(
          p.antitamper
            ? "已启用 ESOV1 2.0 反修改，下次启动生效"
            : "已关闭 ESOV1 2.0 反修改，下次启动生效",
        );
      } catch (e) {
        antitamper.checked = !wanted;
        if (panel.isConnected) $("#prefsError").textContent = String(e);
      } finally {
        antitamper.disabled = false;
      }
    };
    const v3Token = $("#v3Token"),
      v3Save = $("#v3Save"),
      v3Clear = $("#v3Clear");
    v3Save.onclick = async () => {
      if (!app) return toastDesktop();
      try {
        await app.core.invoke("v3_set_grant", { token: v3Token.value });
        v3Token.value = "";
        v3Clear.hidden = false;
        toast("测试领取令牌已保存到本次进程内存；退出登录会清除");
      } catch (e) {
        $("#prefsError").textContent = String(e);
      }
    };
    v3Clear.onclick = async () => {
      if (!app) return toastDesktop();
      await app.core.invoke("v3_clear_grant");
      v3Token.value = "";
      v3Clear.hidden = true;
      toast("已清除内存中的 v3 测试领取令牌");
    };
  }
  $("#openDir").onclick = (e) =>
    pending(e.currentTarget, "正在打开…", async () => {
      if (!app) return toastDesktop();
      try {
        await app.core.invoke("folder", { hope });
        if (panel.isConnected) $("#openDir").textContent = "已打开 ✓";
        await new Promise((resolve) => setTimeout(resolve, 850));
      } catch (e) {
        alert(e);
      }
    });
};
function toastDesktop() {
  dialog.close();
  toast("请在 Tauri 桌面版中使用此功能");
}
function updateUser() {
  $("#user").firstChild.textContent = name || "点击登录";
  window.dispatchEvent(new Event("playerchanged"));
}
function login(start = false) {
  if (busy) return toast("请先退出游戏或等待安装完成");
  if (name) {
    show("统一通行证", '<p></p><button class="primary">退出登录</button>');
    $("article p").textContent = name;
    $(".primary").onclick = async () => {
      await app.core.invoke("logout");
      name = "";
      updateUser();
      dialog.close();
    };
    return;
  }
  show(
    "统一通行证",
    `<p>登录 PureSurvive，密码不会保存在本机。</p><form><input name="username" required placeholder="邮箱 / 用户名" autocomplete="username"><input type="password" name="password" required autocomplete="current-password" placeholder="密码"><p id="error"></p><button class="primary">${start ? "登录并启动" : "登录"}</button></form><button type="button" id="register" class="pill">注册统一通行证</button>`,
  );
  $("#register").append(createElement(ArrowUpRight));
  $("#register").onclick = (e) =>
    pending(e.currentTarget, "正在打开注册页…", async () => {
      if (!app)
        return window.open(
          "https://login.mc-user.com:233/a7f5d138b9ab11f18ae302222b001b2b/register",
          "_blank",
          "noopener,noreferrer",
        );
      try {
        await app.core.invoke("register");
        if ($("#register")) $("#register").textContent = "请在浏览器中完成注册";
        await new Promise((resolve) => setTimeout(resolve, 1600));
      } catch (e) {
        $("#error").textContent = String(e);
      }
    });
  $("form input").focus();
  $("form").onsubmit = async (e) => {
    e.preventDefault();
    if (!app) return toastDesktop();
    const form = e.target;
    const submit = form.querySelector("button");
    if (submit.disabled) return;
    submit.disabled = true;
    submit.setAttribute("aria-busy", "true");
    submit.textContent = "正在登录…";
    $("#error").textContent = "";
    $("#dismiss").disabled = true;
    dialog.oncancel = (e) => e.preventDefault();
    try {
      name = await app.core.invoke(
        "login",
        Object.fromEntries(new FormData(form)),
      );
      updateUser();
      dialog.close();
      if (start) launch();
    } catch (error) {
      $("#error").textContent = String(error);
      submit.disabled = false;
      submit.removeAttribute("aria-busy");
      submit.textContent = start ? "登录并启动" : "登录";
    } finally {
      $("#dismiss").disabled = false;
      dialog.oncancel = null;
    }
  };
}
$("#account").onclick = () => login();
const video = $("#world");
video.muted = true;
video.src = movie;
video.play().catch(() => {});
function enter() {
  if (!$("#intro")) return;
  $("#intro").remove();
  document.body.classList.replace("opening", "welcome");
  localStorage.setItem("introSeen", "1");
  login();
}
if (
  localStorage.introSeen ||
  matchMedia("(prefers-reduced-motion: reduce)").matches
)
  enter();
else {
  $("#skip").onclick = enter;
  setTimeout(enter, 2450);
}
$("#play").onclick = () => (name ? launch() : login(true));
app?.event.listen("progress", (e) => {
  if (!busy) return;
  $("#play span").textContent = e.payload;
  $("#play").setAttribute("aria-busy", String(e.payload !== "游戏运行中"));
});
async function launch() {
  if (busy) return;
  busy = true;
  $("#play").setAttribute("aria-busy", "true");
  $("#play").disabled = true;
  $("#play span").textContent = "准备中…";
  try {
    await app.core.invoke("launch", {
      mods: [...enabled],
      ram: memory(),
      threads: downloadThreads(),
      hope,
      menu: localStorage.menu === "1",
    });
  } catch (e) {
    show("启动提示", "<p></p>");
    $("article p").textContent = String(e);
  } finally {
    busy = false;
    $("#play").removeAttribute("aria-busy");
    document
      .querySelectorAll("#prefs [data-action]")
      .forEach((b) => (b.disabled = false));
    $("#play").disabled = false;
    $("#play span").textContent = "启动游戏";
  }
}
