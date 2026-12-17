//! A tesserax server, started for one run, that embeds texts.

use crate::fetch::tesserax;
use anyhow::{Context, Result, bail, ensure};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

pub(crate) const MODEL: &str = "embeddinggemma-2";
/// Texts per request, the server's launch shape.
const ROWS: usize = 16;
/// The longest wait for a start or a model load.
const PATIENCE: Duration = Duration::from_secs(300);

pub(crate) struct Server {
    child: Child,
    /// Fresh connections only. The server closes idle ones.
    agent: ureq::Agent,
    url: String,
    port_file: PathBuf,
}

impl Server {
    /// Starts tesserax from `dir` on a free local port.
    pub(crate) fn start(dir: &Path) -> Result<Self> {
        let port_file = dir.join(format!("port-{}", std::process::id()));
        let _ = std::fs::remove_file(&port_file);
        let child = tesserax(dir)
            .args(["serve", "--host", "127.0.0.1", "--port", "0", "--port-file"])
            .arg(&port_file)
            .stdout(Stdio::null())
            .spawn()
            .context("starting tesserax; run `fetch` first")?;
        let mut s = Self {
            child,
            agent: ureq::AgentBuilder::new().max_idle_connections(0).build(),
            url: String::new(),
            port_file,
        };
        let start = Instant::now();
        loop {
            if let Ok(port) = std::fs::read_to_string(&s.port_file)
                && let Ok(port) = port.trim().parse::<u16>()
            {
                s.url = format!("http://127.0.0.1:{port}/v1/embeddings");
                return Ok(s);
            }
            if let Some(status) = s.child.try_wait()? {
                bail!("tesserax stopped early: {status}");
            }
            ensure!(start.elapsed() < PATIENCE, "tesserax did not start");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// One request. The server answers 503 while the model loads.
    fn rows(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let body = json!({"model": MODEL, "input": texts}).to_string();
        let start = Instant::now();
        let reply = loop {
            let sent = self
                .agent
                .post(&self.url)
                .set("content-type", "application/json")
                .send_string(&body);
            match sent {
                Err(ureq::Error::Status(503, _)) if start.elapsed() < PATIENCE => {
                    std::thread::sleep(Duration::from_millis(200));
                }
                other => break other.context("tesserax embeddings request")?,
            }
        };
        let reply: Value = serde_json::from_reader(reply.into_reader())?;
        let data = reply["data"].as_array().context("no data in the reply")?;
        ensure!(
            data.len() == texts.len(),
            "tesserax returned {} rows",
            data.len()
        );
        let mut out = vec![Vec::new(); texts.len()];
        for d in data {
            let i = d["index"].as_u64().context("no index")? as usize;
            let row = out.get_mut(i).context("index out of range")?;
            *row = serde_json::from_value(d["embedding"].clone())?;
        }
        Ok(out)
    }

    /// The embedding of each text, in order.
    pub(crate) fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let parts: Result<Vec<_>> = texts.par_chunks(ROWS).map(|c| self.rows(c)).collect();
        Ok(parts?.into_iter().flatten().collect())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.port_file);
    }
}
