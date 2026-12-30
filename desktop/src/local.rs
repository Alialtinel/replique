use crate::{home, json, Result, V};
use std::{
    net::{TcpListener, TcpStream},
    os::windows::process::CommandExt,
    process::{Child, Command},
    time::Duration,
};
#[derive(Default)]
pub struct Engine(Option<(Child, u16)>);
impl Engine {
    pub fn prepare(&mut self, v: &mut V) -> Result<()> {
        if v["mode"] != "local" {
            return Ok(());
        }
        let dir = home().join("engine");
        if !dir.join("model.gguf").exists() {
            return Err(
                "Local model missing. Choose another provider or install engine/model.gguf.".into(),
            );
        }
        if self
            .0
            .as_mut()
            .is_some_and(|(p, _)| p.try_wait().ok().flatten().is_some())
        {
            self.0 = None
        }
        if self.0.is_none() {
            let port = TcpListener::bind("127.0.0.1:0")
                .and_then(|s| s.local_addr())
                .map_err(|e| e.to_string())?
                .port();
            let p = Command::new(dir.join("llama-server.exe"))
                .current_dir(dir)
                .args([
                    "-m",
                    "model.gguf",
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                    "-c",
                    "8192",
                    "-np",
                    "1",
                    "--alias",
                    env!("CARGO_PKG_NAME"),
                    "--no-webui",
                ])
                .creation_flags(0x08000000)
                .spawn()
                .map_err(|e| format!("Cannot start llama-server. {e}"))?;
            self.0 = Some((p, port));
        }
        let (p, port) = self.0.as_mut().unwrap();
        for _ in 0..300 {
            if let Ok(Some(_)) = p.try_wait() {
                return Err("Local model stopped. Check available memory and engine files.".into());
            }
            if TcpStream::connect_timeout(
                &([127, 0, 0, 1], *port).into(),
                Duration::from_millis(100),
            )
            .is_ok()
            {
                let url = format!("http://127.0.0.1:{port}");
                if super::provider::fetch(&format!("{url}/health"), vec![], None).is_ok() {
                    v["url"] = json!(format!("{url}/v1/chat/completions"));
                    v["model"] = json!(env!("CARGO_PKG_NAME"));
                    v["key"] = V::Null;
                    return Ok(());
                }
            }
            std::thread::sleep(Duration::from_millis(250))
        }
        Err("Local model startup timed out.".into())
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        if let Some((mut p, _)) = self.0.take() {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}
