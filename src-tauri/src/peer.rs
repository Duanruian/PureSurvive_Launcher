use super::*;
use std::{
    collections::HashMap,
    io::Read,
    net::{Shutdown, TcpListener, TcpStream},
    sync::{atomic::AtomicBool, Arc, LazyLock},
};
use tauri::ipc::Channel;

#[tauri::command]
pub async fn signal(
    action: String,
    id: String,
    key: String,
    data: String,
) -> Result<String, String> {
    worker(move || {
        ensure!(
            matches!(
                action.as_str(),
                "create" | "offer" | "answer" | "poll" | "cancel" | "health"
            ) && id.bytes().all(|b| b.is_ascii_hexdigit())
                && id.len() <= 16
                && data.len() <= 32768,
            "无效请求"
        );
        static HTTP: std::sync::OnceLock<Client> = std::sync::OnceLock::new();
        if HTTP.get().is_none() {
            let cert = reqwest::Certificate::from_der(include_bytes!("../signal.der"))?;
            let _ = HTTP.set(
                Client::builder()
                    .tls_built_in_root_certs(false)
                    .add_root_certificate(cert)
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(Duration::from_secs(10))
                    .build()?,
            );
        }
        let tail = if id.is_empty() {
            String::new()
        } else {
            format!("/{id}")
        };
        let r = HTTP
            .get()
            .unwrap()
            .post(format!("https://36.140.129.55:11451/{action}{tail}"))
            .header("X-Owner", key)
            .body(data)
            .send()
            .context("联机服务连接失败")?;
        ensure!(
            r.status().is_success(),
            "房间不存在、已满或已过期 ({})",
            r.status()
        );
        Ok(r.text()?)
    })
    .await
}

struct Bridge {
    closed: AtomicBool,
    streams: Mutex<HashMap<u32, TcpStream>>,
    events: Channel<Value>,
}
static CURRENT: Mutex<Option<Arc<Bridge>>> = Mutex::new(None);
fn current() -> Result<Arc<Bridge>, String> {
    CURRENT.lock().unwrap().clone().ok_or("联机已关闭".into())
}
impl Bridge {
    fn drop_stream(&self, id: u32) {
        if let Some(s) = self.streams.lock().unwrap().remove(&id) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
    fn attach(self: &Arc<Self>, id: u32, mut s: TcpStream) -> Result<()> {
        // Winsock inherits nonblocking mode from the guest listener.
        s.set_nonblocking(false)?;
        s.set_nodelay(true)?;
        s.set_write_timeout(Some(Duration::from_secs(15)))?;
        {
            let mut streams = self.streams.lock().unwrap();
            ensure!(
                !self.closed.load(Ordering::SeqCst)
                    && streams.len() < 8
                    && !streams.contains_key(&id),
                "连接数超限"
            );
            streams.insert(id, s.try_clone()?);
        }
        let b = self.clone();
        std::thread::spawn(move || {
            let mut buf = [0; 16384];
            if b.events.send(json!({"id":id,"op":"open"})).is_ok() {
                while let Ok(n) = s.read(&mut buf) {
                    if n==0 || b.events.send(json!({"id":id,"op":"data","data":base64::Engine::encode(&base64::engine::general_purpose::STANDARD,&buf[..n])})).is_err(){break}
                }
            }
            b.drop_stream(id);
            let _ = b.events.send(json!({"id":id,"op":"end"}));
        });
        Ok(())
    }
}
#[tauri::command]
pub fn disconnect() {
    if let Some(b) = CURRENT.lock().unwrap().take() {
        b.closed.store(true, Ordering::SeqCst);
        for (_, s) in b.streams.lock().unwrap().drain() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}
static HOST: LazyLock<Mutex<Option<u16>>> = LazyLock::new(|| Mutex::new(None));
#[tauri::command]
pub fn bridge(port: u16, events: Channel<Value>) -> Result<u16, String> {
    disconnect();
    if port != 0 && port < 1024 {
        return Err("请使用游戏显示的局域网端口".into());
    }
    let b = Arc::new(Bridge {
        closed: AtomicBool::new(false),
        streams: Mutex::new(HashMap::new()),
        events,
    });
    *HOST.lock().unwrap() = (port != 0).then_some(port);
    *CURRENT.lock().unwrap() = Some(b.clone());
    if port != 0 {
        return Ok(port);
    }
    let listener =
        TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let local = listener.local_addr().map_err(|e| e.to_string())?.port();
    std::thread::spawn(move || {
        let mut id = 0;
        while !b.closed.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((s, _)) => {
                    id += 1;
                    let _ = b.attach(id, s);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(25))
                }
                _ => break,
            }
        }
    });
    Ok(local)
}
#[tauri::command]
pub async fn packet(op: String, id: u32, data: String) -> Result<(), String> {
    let b = current()?;
    let port = *HOST.lock().unwrap();
    worker(move || {
        match op.as_str() {
            "open" => {
                let port = port.context("无法反向连接")?;
                b.attach(
                    id,
                    TcpStream::connect_timeout(
                        &([127, 0, 0, 1], port).into(),
                        Duration::from_secs(3),
                    )?,
                )?;
            }
            "end" => b.drop_stream(id),
            "data" => {
                ensure!(data.len() <= 22000, "数据过大");
                let mut s = b
                    .streams
                    .lock()
                    .unwrap()
                    .get(&id)
                    .context("连接已关闭")?
                    .try_clone()?;
                s.write_all(&base64::Engine::decode(
                    &base64::engine::general_purpose::STANDARD,
                    data,
                )?)?;
            }
            _ => bail!("未知数据"),
        }
        Ok(())
    })
    .await
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn live() {
        assert_eq!(
            tauri::async_runtime::block_on(super::signal(
                "health".into(),
                String::new(),
                String::new(),
                String::new()
            ))
            .unwrap(),
            "ok"
        );
    }
}
