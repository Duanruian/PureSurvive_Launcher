// Launch two isolated copies of the release build and exercise a TCP echo through WebRTC.
const { chromium } = require("../promo/node_modules/playwright-core");
const { spawn } = require("node:child_process");
const net = require("node:net"),
  fs = require("node:fs"),
  os = require("node:os"),
  path = require("node:path");
const { once } = require("node:events");
const children = [];
async function client(port) {
  const userData = fs.mkdtempSync(path.join(os.tmpdir(), "hope-peer-"));
  const proc = spawn(
    path.resolve("src-tauri/target/release/puresurvive.exe"),
    [],
    {
      env: {
        ...process.env,
        WEBVIEW2_USER_DATA_FOLDER: userData,
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
      },
    },
  );
  children.push(proc);
  const endpoint = `http://127.0.0.1:${port}`;
  await new Promise((resolve, reject) => {
    const deadline = Date.now() + 20000;
    const ready = async () => {
      try {
        if (
          (await fetch(endpoint + "/json/list").then((r) => r.json())).some(
            (t) => t.type === "page",
          )
        )
          return resolve();
      } catch {}
      if (Date.now() > deadline)
        return reject(Error("WebView2 startup timeout"));
      setTimeout(ready, 250);
    };
    ready();
  });
  const browser = await chromium.connectOverCDP(endpoint, { timeout: 15000 });
  const ctx = browser.contexts()[0];
  const page = ctx.pages()[0] || (await ctx.waitForEvent("page"));
  page.on("pageerror", (err) => console.error(err.message));
  await page.waitForSelector("#register");
  await page.evaluate(async () => {
    const original = window.FormData;
    let count = 0,feedback=false;
    const form = document.querySelector('form');
    const btn = form.querySelector('button');
    // Attempt a second click during submission, then fail before any network call.
    window.FormData = class {
      constructor(){
        count++;
        feedback=btn.disabled && btn.getAttribute('aria-busy')==='true';
        if(count===1)btn.click();
        throw Error('Simulated form error');
      }
    };
    try {
      for (const input of form.querySelectorAll("input")) input.value = "test";
      btn.click();
      if (count!==1||!feedback||btn.disabled)
        throw Error("Duplicate login or missing feedback");
    } finally {
      window.FormData = original;
    }
  });
  await page.locator("#dismiss").click();
  await page.waitForSelector('#register',{state:'detached'});
  await page.click("#settings");
  await page.waitForSelector("#directoryPath[title]");
  await page.fill("#ram", "9");
  await page.fill("#threads", "1");
  if ((await page.innerText("#threadsValue")) !== "1 线程")
    throw Error("Minimum threads");
  await page.fill("#threads", "512");
  if ((await page.innerText("#threadsValue")) !== "512 线程")
    throw Error("Maximum threads");
  if ((await page.innerText("#ramValue")) !== "9 GB") throw Error("Slider");
  await page.click("#dismiss");
  await page.waitForSelector('#prefs',{state:'detached'});
  await page.click("#settings");
  if ((await page.inputValue("#ram")) !== "9") throw Error("Saved memory");
  await page.click("#dismiss");
  await page.waitForSelector('#prefs',{state:'detached'});
  await page.locator("#hope").click();
  await page.click("#settings");
  if ((await page.inputValue("#ram")) !== "6") throw Error("Pack settings");
  if ((await page.inputValue("#threads")) !== "512")
    throw Error("Shared threads");
  await page.click("#dismiss");
  await page.waitForSelector('#prefs',{state:'detached'});
  if ((await page.locator("h1").innerText()) !== "Hope and Despair")
    throw Error("Pack switch");
  await page.locator("#peer").click();
  await page.evaluate(() => {
    const original = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = async (...args) => {
      try {
        return await original(...args);
      } catch (e) {
        console.log("invoke error", args[0], String(e));
        throw e;
      }
    };
    const send = RTCDataChannel.prototype.send;
    RTCDataChannel.prototype.send = function (data) {
      let m = JSON.parse(data);
      if (m.op !== "data") console.log("RTC", m.op, m.id);
      return send.call(this, data);
    };
  });
  await page.evaluate(() =>
    new MutationObserver(() =>
      console.log(
        document
          .querySelector("#roomStatus")
          ?.innerText.replace(/[a-f0-9]{16}/g, "…"),
      ),
    ).observe(document.querySelector("#roomStatus"), { childList: true }),
  );
  page.on("console", (m) => {
    if (m.type() === "log") console.log(m.text());
  });
  return page;
}
async function run() {
  const server = net
    .createServer((s) => {
      console.log("host accepted");
      s.pipe(s);
    })
    .listen(0, "127.0.0.1");
  await once(server, "listening");
  const [a, b] = await Promise.all([client(19231), client(19232)]);
  await a.fill("#host input", String(server.address().port));
  await a.click("#host button");
  await a.waitForFunction(() =>
    /[a-f0-9]{16}$/.test(document.querySelector("#roomStatus").textContent),
  );
  await b.fill("#join input", (await a.innerText("#roomStatus")).slice(-16));
  await b.click("#join button");
  await b.waitForSelector("#peer.online", { timeout: 45000 });
  const port = Number((await b.innerText("#roomStatus")).split(":").pop());
  console.log("ports", server.address().port, port);
  await Promise.all(
    [a, b].map((page) =>
      page.evaluate(async () => {
        try {
          await window.__TAURI__.core.invoke("packet", {
            op: "end",
            id: 99,
            data: "",
          });
          console.log("packet ok");
        } catch (e) {
          console.log(String(e));
        }
      }),
    ),
  );
  for (const size of [5, 262144]) {
    const socket = net.connect(port, "127.0.0.1");
    await once(socket, "connect");
    const payload = require("node:crypto").randomBytes(size);
    socket.write(payload);
    let received = Buffer.alloc(0);
    for await (const chunk of socket) {
      received = Buffer.concat([received, chunk]);
      if (received.length >= size) break;
    }
    if (!payload.equals(received))
      throw Error(`Data mismatch ${size} vs ${received.length}`);
    console.log(size, "bytes echoed");
    socket.destroy();
  }
  await a.click("#roomStop");
  server.close();
}
function finish(code) {
  for (const p of children) p.kill();
  process.exit(code);
}
setTimeout(() => finish(2), 100000);
run().then(
  () => finish(0),
  (e) => {
    console.error(e.message);
    finish(1);
  },
);
