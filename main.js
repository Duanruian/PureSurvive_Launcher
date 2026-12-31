import "./cubes.js";
import { setupPeer } from "./peer.js";
import movie from "./dingzhi.mp4";
import {
  createIcons,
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
setupPeer({ app, show, toast, toastDesktop });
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
  updating = false;
function renderUpdate() {
  const button = $("#updateLauncher");
  if (!button) return;
  button.disabled = updating;
  button.textContent = updating
    ? "正在处理…"
    : updateInfo?.newer
      ? `下载启动器 v${updateInfo.latest}`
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
  renderUpdate();
  try {
    updateInfo = await app.core.invoke("launcher_update", { requested });
    $("#settings").classList.toggle("has-update", updateInfo.newer);
    if (requested)
      alert(
        "更新包已校验，下载目录已打开。请退出启动器，解压新版后运行 PureSurvive.exe。",
      );
    else if (auto && updateInfo.newer)
      toast(`启动器 v${updateInfo.latest} 已发布，请在设置中下载`);
  } catch (e) {
    updateInfo = null;
    if (!auto) alert(`更新失败：${e}`);
  } finally {
    updating = false;
    renderUpdate();
  }
}
checkUpdate(true);
$("#settings").onclick = () => {
  show(
    "启动器设置",
    "<label>最大内存<select>" +
      [2, 3, 4, 6, 8, 12, 16]
        .map((n) => `<option value="${n}">${n} GB</option>`)
        .join("") +
      "</select></label><hr>" +
      (hope
        ? "<p>GitHub Releases · Forge · Java 17<br>建议分配 6–8 GB 内存。新版本使用独立存档。</p>"
        : `<label>启动时进入主菜单（联机）<input id="menu" type="checkbox" ${localStorage.menu === "1" ? "checked" : ""}></label><p>游戏与 Fabric：BMCLAPI<br>模组与光影：MCIM<br>Java 25：清华大学开源软件镜像站</p>`) +
      '<button class="primary">打开游戏目录</button><hr><p id="updateInfo"></p><button class="primary" id="updateLauncher"></button>',
  );
  renderUpdate();
  $("#updateLauncher").onclick = () => checkUpdate();
  if (!hope)
    $("#menu").onchange = (e) =>
      (localStorage.menu = e.target.checked ? "1" : "0");
  $("select").value = localStorage.ram || (hope ? 6 : 4);
  $("select").onchange = (e) => (localStorage.ram = e.target.value);
  $(".primary").onclick = async () => {
    if (!app) return toastDesktop();
    try {
      await app.core.invoke("folder", { hope });
    } catch (e) {
      alert(e);
    }
  };
};
function toastDesktop() {
  dialog.close();
  toast("请在 Tauri 桌面版中使用此功能");
}
function updateUser() {
  $("#user").firstChild.textContent = name || "点击登录";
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
    `<p>登录 PureSurvive，密码不会保存在本机。</p><form><input name="username" required placeholder="邮箱 / 用户名" autocomplete="username"><input type="password" name="password" required autocomplete="current-password" placeholder="密码"><p id="error"></p><button class="primary">${start ? "登录并启动" : "登录"}</button></form>`,
  );
  $("form input").focus();
  $("form").onsubmit = async (e) => {
    e.preventDefault();
    if (!app) return toastDesktop();
    const form = e.target;
    form.querySelector("button").disabled = true;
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
      form.querySelector("button").disabled = false;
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
app?.event.listen("progress", (e) => ($("#play span").textContent = e.payload));
async function launch() {
  busy = true;
  $("#play").disabled = true;
  $("#play span").textContent = "准备中…";
  try {
    await app.core.invoke("launch", {
      mods: [...enabled],
      ram: Number(localStorage.ram || (hope ? 6 : 4)),
      hope,
      menu: localStorage.menu === "1",
    });
  } catch (e) {
    show("启动提示", "<p></p>");
    $("article p").textContent = String(e);
  } finally {
    busy = false;
    $("#play").disabled = false;
    $("#play span").textContent = "启动游戏";
  }
}
