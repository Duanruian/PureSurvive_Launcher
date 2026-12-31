export function setupPeer({ app, show, toast, toastDesktop }) {
  const $ = (q) => document.querySelector(q),
    wait = (ms) => new Promise((r) => setTimeout(r, ms));
  let session,
    message = "",
    copy = "";
  const invoke = (name, args) => app.core.invoke(name, args);
  const signal = (action, id = "", key = "", data = "") =>
    invoke("signal", { action, id, key, data });
  function display(text, value = "") {
    message = text;
    copy = value;
    $("#peer span").textContent = session?.connected
      ? "P2P 已直连"
      : session
        ? "P2P 连接中"
        : "P2P 联机";
    $("#peer").classList.toggle("online", !!session?.connected);
    if ($("#roomStatus")) {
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
    const s = (session = { pc });
    const fail = () => stop(s, "无法直连或连接中断，请更换网络后重试。");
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
            const { op, id, data = "" } = JSON.parse(e.data);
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
          display(
            host
              ? "好友已直连，请保持世界开放。"
              : "已直连。在多人游戏 → 直接连接中输入：",
            host ? "" : `127.0.0.1:${local}`,
          );
        } catch (e) {
          stop(s, String(e));
        }
      };
    };
    try {
      if (host) wire(pc.createDataChannel("minecraft"));
      else {
        pc.ondatachannel = (e) => wire(e.channel);
        await pc.setRemoteDescription(JSON.parse(await signal("offer", code)));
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
      const data = JSON.stringify(pc.localDescription);
      if (host) {
        [s.id, s.key] = (await signal("create", "", "", data)).split(":");
        if (session !== s) return;
        display("把房间码发给一位好友，5 分钟内有效：", s.id);
        while (session === s) {
          await wait(1800);
          if (session !== s) return;
          const answer = await signal("poll", s.id, s.key);
          if (answer) {
            await pc.setRemoteDescription(JSON.parse(answer));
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
      `<p>双方使用相同整合包，保持启动器打开。仅向可信好友分享房间码，直连会向对方公开 IP。</p>
      <div id="roomForms"><p>房主：进入单人世界 → 对局域网开放，填写游戏显示的端口。</p>
      <form id="host"><input required type="number" min="1024" max="65535" placeholder="局域网端口"><button class="primary">创建房间</button></form><hr>
      <form id="join"><input required pattern="[0-9a-fA-F]{16}" placeholder="好友的 16 位房间码"><button class="primary">加入房间</button></form></div>
      <p id="roomStatus"></p><button id="roomCopy" class="primary">复制</button><button id="roomStop" class="primary">结束联机</button>`,
    );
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
