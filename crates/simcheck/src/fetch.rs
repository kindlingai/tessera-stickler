//! Downloads tesserax and EmbeddingGemma 2's K4 weights.

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

/// The tesserax release. Cached embeddings depend on it.
pub(crate) const TESSERA: &str = "0.8.6";
const REPO: &str = "kindlingai/embeddinggemma-2-exlr8-mixed-k";
/// The weights revision. Cached embeddings depend on it.
pub(crate) const REVISION: &str = "ac98b5925dec74a5ab2f036feb7718d99f56f78f";
/// Each release binary by OS and CPU, with its SHA-256.
pub(crate) const BUILDS: [(&str, &str, &str, &str); 3] = [
    (
        "linux",
        "x86_64",
        "tesserax-linux-x64",
        "32d55c8fb524c3cab3ff33a9ad6bc28bc23f872e47cde9ad836a12173ee4aaf7",
    ),
    (
        "linux",
        "aarch64",
        "tesserax-linux-arm64",
        "174ac28197d6812663af2dad4b9f06556a90b2eaffa92f7d1442ca9139cc3c6c",
    ),
    (
        "macos",
        "aarch64",
        "tesserax-darwin-arm64",
        "fbef2bca89458f74719b5397905b91ed95f50d81238de1e2ef3d8a26f41084a7",
    ),
];
const HOST: &str = "github.com";

/// An agent on the environment's proxy, honouring `NO_PROXY`.
fn agent() -> Result<ureq::Agent> {
    match stickler_findings::proxy(HOST) {
        Some(url) => Ok(ureq::AgentBuilder::new()
            .proxy(ureq::Proxy::new(&url)?)
            .build()),
        None => Ok(ureq::Agent::new()),
    }
}

/// Tesserax on the recipe in `dir`, keeping its files there.
pub(crate) fn tesserax(dir: &Path) -> Command {
    let mut c = Command::new(dir.join("tesserax"));
    c.arg("--recipe").arg(dir);
    c.env("TESSERA_RECIPES", dir.join("recipes"));
    c.env("TESSERA_KERNEL_CACHE", dir.join("kernels"));
    c
}

/// Writes the verified binary to `to`.
fn binary(to: &Path) -> Result<()> {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    let Some((_, _, name, want)) = BUILDS.iter().find(|b| (b.0, b.1) == (os, arch)) else {
        bail!("tesserax {TESSERA} has no {os} {arch} build");
    };
    let url = format!("https://{HOST}/kindlingai/tessera/releases/download/v{TESSERA}/{name}");
    let mut body = agent()?.get(&url).call().context(url)?.into_reader();
    let part = to.with_extension("part");
    let mut file = File::create(&part)?;
    let (mut hash, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = body.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])?;
    }
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    ensure!(got == *want, "{name}: SHA-256 {got}, want {want}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o755))?;
    }
    drop(file);
    Ok(std::fs::rename(part, to)?)
}

/// Writes tesserax, its recipe and the weights into `out`.
pub fn fetch(out: &Path) -> Result<()> {
    std::fs::create_dir_all(out)?;
    binary(&out.join("tesserax"))?;
    let recipe = format!(
        "name = \"stickler-simcheck\"\nabout = \"EmbeddingGemma 2 K4 text embeddings\"\n\
         [weights]\nhf = \"{REPO}@{REVISION}\"\n[serve]\ntask = \"embed\"\n\
         served_model_name = \"{MODEL}\"\n",
        MODEL = crate::server::MODEL
    );
    std::fs::write(out.join("recipe.toml"), recipe)?;
    let status = tesserax(out).arg("fetch").status()?;
    ensure!(status.success(), "tesserax fetch failed");
    Ok(())
}
