export function setupPeer({ app, show, toast, toastDesktop, playerName }) {
  const $ = (q) => document.querySelector(q),
    wait = (ms) => new Promise((r) => setTimeout(r, ms));
  let session,
    message = "",
    copy = "";
  const invoke = (name, args) => app.core.invoke(name, args);
  const signal = (action, id = "", key = "", data = "") =>
    invoke("signal", { action, id, key, data });
  const guest = `访客 ${crypto.getRandomValues(new Uint16Array(1))[0].toString(16).padStart(4, "0")}`;
  const me = () => playerName() || guest;
  const clean = (name) =>
    typeof name === "string"
      ? name
          .replace(/[^\p{L}\p{N}_ .-]/gu, "")
          .trim()
          .slice(0, 32)
      : "";
  let draftPort = "",
    draftCode = "",
    scanGeneration = 0;
  function members() {
    const box = $("#members");
    if (!box) return;
    box.hidden = !session;
    box.replaceChildren();
    if (!session) return;
    const heading = document.createElement("strong");
    heading.textContent = `房间成员 · ${session.connected ? 2 : 1}/2`;
    box.append(heading);
    const people = [[me() + "（我）", session.host ? "房主" : "好友"]];
    if (session.connected)
      people.push([session.remote || "访客", session.host ? "好友" : "房主"]);
    if (!session.host) people.reverse();
    for (const [name, role] of people) {
      const row = document.createElement("div"),
        tag = document.createElement("span");
      row.textContent = name;
      tag.textContent = role;
      row.append(tag);
      box.append(row);
    }
  }
  window.addEventListener("playerchanged", () => {
    members();
    if (session?.names && session.dc?.readyState === "open")
      session.dc.send(JSON.stringify({ op: "member", name: me() }));
  });
  async function discover() {
    const generation = ++scanGeneration,
      list = $("#lanList"),
      hint = $("#lanHint"),
      input = $("#host input");
    if (!list || session) return;
    const live = () =>
      generation === scanGeneration && list.isConnected && !session;
    let autoPort = "",
      last = [];
    input.oninput = () => {
      draftPort = input.value;
      autoPort = "";
    };
    while (live()) {
      try {
        const found = await invoke("lan_worlds");
        if (!live()) return;
        const now = Date.now();
        for (const w of found) {
          const key = `${w.local ? "local" : w.ip}:${w.port}`;
          last = last.filter((x) => x.key !== key);
          last.push({ ...w, key, now });
        }
        last = last
          .filter((w) => now - w.now < 6000)
          .sort((a, b) => Number(b.local) - Number(a.local) || a.port - b.port);
        const local = last.filter((w) => w.local);
        if (!input.value || input.value === autoPort) {
          autoPort = local.length === 1 ? String(local[0].port) : "";
          input.value = autoPort;
        }
        hint.textContent = last.length
          ? `发现 ${last.length} 个世界 · ${autoPort ? "已填入本机端口" : "本机可开房，其他设备可复制地址"}`
          : "正在监听局域网… 也可手动填写端口";
        const signature = JSON.stringify(last.map((w) => [w.key, w.title]));
        if (list.dataset.worlds === signature) continue;
        list.dataset.worlds = signature;
        list.replaceChildren();
        for (const w of last) {
          const button = document.createElement("button"),
            title = document.createElement("span"),
            action = document.createElement("small");
          const address = `${w.ip}:${w.port}`;
          title.textContent = `${w.title || "局域网世界"} · ${w.local ? "本机" : w.ip}:${w.port}`;
          action.textContent = w.local ? "使用端口" : "复制地址";
          button.append(title, action);
          list.append(button);
          button.onclick = async () => {
            if (w.local) {
              autoPort = "";
              draftPort = input.value = String(w.port);
              input.focus();
            } else
              try {
                await navigator.clipboard.writeText(address);
                action.textContent = "已复制";
              } catch {
                hint.textContent = address;
              }
          };
        }
      } catch {
        if (live()) hint.textContent = "无法监听局域网，请手动填写端口";
        return;
      }
    }
  }
  function display(text, value = "") {
    message = text;
    copy = value;
    $("#peer span").textContent = session?.connected
      ? "P2P 已直连 · 2/2"
      : session
        ? session.id
          ? "房间等待中 · 1/2"
          : "P2P 连接中"
        : "P2P 联机";
    $("#peer").classList.toggle("online", !!session?.connected);
    if ($("#roomStatus")) {
      members();
      $("#roomStatus").textContent = text + " " + value;
      $("#roomCopy").hidden = !value;
      $("#roomStop").hidden = !session;
      $("#roomForms").hidden = !!session;
    } else if (text) toast(text);
  }
  function stop(s, text = "") {
    if (!s || session !== s) return;
    session = null;
    s.pc.close();
    invoke("disconnect").catch(() => {});
    if (s.key) signal("cancel", s.id, s.key).catch(() => {});
    display(text);
    discover();
  }
  async function start(port, code) {
    if (session) return;
    const host = !!port;
    const pc = new RTCPeerConnection({
      iceServers: [
        {
          urls: [
            "stun:stun.miwifi.com:3478",
            "stun:stun.l.google.com:19302",
            "stun:stun.cloudflare.com:3478",
          ],
        },
      ],
    });
    scanGeneration++;
    const s = (session = { pc, host });
    const fail = () =>
      stop(
        s,
        s.connected
          ? `${s.remote || "好友"} 已离开或连接中断。`
          : "无法直连，请更换网络后重试。",
      );
    async function remoteDescription(data) {
      const remote = JSON.parse(data);
      s.remote = clean(remote.member);
      s.names = remote.names === 1;
      await pc.setRemoteDescription({ type: remote.type, sdp: remote.sdp });
    }
    display("正在获取网络地址…");
    pc.onconnectionstatechange = () => {
      if (pc.connectionState === "failed") fail();
    };
    const wire = (dc) => {
      dc.onclose = fail;
      dc.onerror = fail;
      let pending = Promise.resolve(),
        queued = 0;
      dc.onmessage = (e) => {
        if (
          typeof e.data !== "string" ||
          e.data.length > 24000 ||
          (queued += e.data.length) > 8388608
        )
          return fail();
        pending = pending
          .then(async () => {
            queued -= e.data.length;
            if (session !== s) return;
            const { op, id, data = "", name } = JSON.parse(e.data);
            if (op === "member" && s.names) {
              s.remote = clean(name);
              members();
              return;
            }
            if (
              !["open", "data", "end"].includes(op) ||
              (!host && op === "open")
            )
              return fail();
            try {
              await invoke("packet", { op, id, data });
            } catch {
              if (op !== "end" && session === s)
                dc.send(JSON.stringify({ op: "end", id }));
            }
          })
          .catch(fail);
      };
      dc.onopen = async () => {
        if (session !== s) return;
        const events = new app.core.Channel();
        events.onmessage = (m) => {
          if (session !== s || (host && m.op === "open")) return;
          if (dc.bufferedAmount > 8388608) return fail();
          try {
            dc.send(JSON.stringify(m));
          } catch {
            fail();
          }
        };
        try {
          s.events = events;
          const local = await invoke("bridge", { port, events });
          if (session !== s) return;
          s.connected = true;
          s.dc = dc;
          if (s.names) dc.send(JSON.stringify({ op: "member", name: me() }));
          display(
            host
              ? "已直连，请保持世界开放。"
              : "已直连。在多人游戏 → 直接连接中输入：",
            host ? "" : `127.0.0.1:${local}`,
          );
          if (!$("#roomStatus")) toast(`${s.remote || "好友"} 已加入房间`);
        } catch (e) {
          stop(s, String(e));
        }
      };
    };
    try {
      if (host) wire(pc.createDataChannel("minecraft"));
      else {
        pc.ondatachannel = (e) => wire(e.channel);
        await remoteDescription(await signal("offer", code));
      }
      await pc.setLocalDescription(
        host ? await pc.createOffer() : await pc.createAnswer(),
      );
      const limit = Date.now() + 6500;
      while (
        session === s &&
        pc.iceGatheringState !== "complete" &&
        Date.now() < limit
      )
        await wait(100);
      if (session !== s) return;
      const data = JSON.stringify({
        ...pc.localDescription.toJSON(),
        member: me(),
        names: 1,
      });
      if (host) {
        [s.id, s.key] = (await signal("create", "", "", data)).split(":");
        if (session !== s) return;
        display("把房间码发给一位好友，5 分钟内有效：", s.id);
        while (session === s) {
          await wait(1800);
          if (session !== s) return;
          const answer = await signal("poll", s.id, s.key);
          if (answer) {
            await remoteDescription(answer);
            break;
          }
        }
      } else await signal("answer", code, "", data);
      if (session !== s) return;
      if (!s.connected) display("正在建立 P2P 直连…");
      setTimeout(() => {
        if (!s.connected) fail();
      }, 35000);
    } catch (e) {
      stop(s, String(e));
    }
  }
  $("#peer").onclick = () => {
    if (!app) return toastDesktop();
    show(
      "P2P 联机",
      `<button id="roomMin" title="最小化到侧栏" aria-label="最小化房间">−</button>
      <div id="members" class="pane" hidden></div>
      <div id="roomForms"><p>进入单人世界 → 对局域网开放，启动器会自动识别本机端口。</p>
      <div class="pane" id="lan"><div id="lanHint">正在监听局域网…</div><div id="lanList"></div></div>
      <form id="host"><input required type="number" min="1024" max="65535" placeholder="局域网端口"><button class="primary">创建房间</button></form><hr>
      <form id="join"><input required pattern="[0-9a-fA-F]{16}" placeholder="好友的 16 位房间码"><button class="primary">加入房间</button></form></div>
      <p id="roomStatus" role="status"></p><button id="roomCopy" class="primary">复制</button><button id="roomStop" class="primary">结束联机</button>
      <p id="roomNote">仅邀请可信好友。直连会共享 IP 和角色名；成员列表显示启动器连接状态。最小化后点击侧栏恢复。</p>`,
    );
    $("#roomMin").onclick = () => {
      $("dialog").close();
      toast("房间已收起，点击侧栏 P2P 恢复");
    };
    $("#host input").value = draftPort;
    $("#join input").value = draftCode;
    $("#join input").oninput = (e) => (draftCode = e.target.value);
    discover();
    $("#host").onsubmit = (e) => {
      e.preventDefault();
      start(Number($("#host input").value));
    };
    $("#join").onsubmit = (e) => {
      e.preventDefault();
      start(0, $("#join input").value.toLowerCase());
    };
    $("#roomStop").onclick = () => stop(session);
    $("#roomCopy").onclick = async () => {
      try {
        await navigator.clipboard.writeText(copy);
        $("#roomCopy").textContent = "已复制";
      } catch {
        alert("请手动复制");
      }
    };
    display(message, copy);
  };
}
