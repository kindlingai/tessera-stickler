//! Downloads EmbeddingGemma 2's K4 weights for tessera.

use anyhow::{Context, Result, ensure};
use std::fs::File;
use std::path::Path;
use tessera_frontend_settings::{HUB, resolve};

const REPO: &str = "kindlingai/embeddinggemma-2-exlr8-mixed-k";
/// The weights revision. Cached embeddings depend on it.
pub(crate) const REVISION: &str = "ac98b5925dec74a5ab2f036feb7718d99f56f78f";
/// Towers and notes the text embedder never reads.
const SKIP: [&str; 5] = [
    "exlr8-dense-audio-",
    "exlr8-dense-vision-",
    "hashes/",
    "README",
    ".",
];

/// An agent on the hub's proxy, honouring `NO_PROXY`.
fn agent() -> Result<ureq::Agent> {
    match stickler_findings::proxy(HUB) {
        Some(url) => Ok(ureq::AgentBuilder::new()
            .proxy(ureq::Proxy::new(&url)?)
            .build()),
        None => Ok(ureq::Agent::new()),
    }
}

/// Writes the text tower, vocabulary, config and tokenizer into `out`.
pub fn fetch(out: &Path) -> Result<()> {
    let agent = agent()?;
    let list = format!("https://{HUB}/api/models/{REPO}/tree/{REVISION}?recursive=true");
    let tree: Vec<serde_json::Value> =
        serde_json::from_reader(agent.get(&list).call()?.into_reader())?;
    for entry in tree.iter().filter(|e| e["type"] == "file") {
        let name = entry["path"].as_str().context("no path")?;
        if SKIP.iter().any(|s| name.starts_with(s)) {
            continue;
        }
        let path = out.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(out))?;
        let url = resolve(REPO, REVISION, name);
        let mut body = agent.get(&url).call().context(url)?.into_reader();
        let n = std::io::copy(&mut body, &mut File::create(&path)?)?;
        ensure!(Some(n) == entry["size"].as_u64(), "{name}: {n} bytes");
    }
    Ok(())
}
