//! Self-update from GitHub releases (or from source).
//!
//! Trust chain for release updates (fails closed at every step):
//!   1. SHA256SUMS + SHA256SUMS.minisig are downloaded over HTTPS only.
//!   2. The signature must verify against the public key compiled into this
//!      binary (keys/release.pub). The private key never touches GitHub or CI.
//!   3. The signed trusted comment must be exactly "chuckline <tag>", so an old
//!      signed checksum list can't be replayed as a newer release.
//!   4. The tarball's SHA-256 must match its line in the signed list *before*
//!      it is unpacked.
//!   5. The unpacked binary must run and report the expected version, and that
//!      version must be newer than ours (no downgrades).
//!   6. Only then is it renamed over the old binary (atomic on one filesystem).
use crate::util;
use std::path::{Path, PathBuf};
use std::process::Command;

const DEFAULT_REPO: &str = "stefanskotte/chuckline";
const CHECK_INTERVAL_MS: u64 = 24 * 3600 * 1000;
const RELEASE_PUBKEY: &str = include_str!("../keys/release.pub");

fn release_key() -> Result<minisign_verify::PublicKey, String> {
    minisign_verify::PublicKey::decode(RELEASE_PUBKEY.trim()).map_err(|_| {
        "this is a local development build without the release signing key, so it can't \
         verify release downloads (and won't install unverified ones). Switch to the signed \
         release once with: curl -fsSL https://raw.githubusercontent.com/stefanskotte/chuckline/main/install.sh | bash"
            .to_string()
    })
}

fn repo() -> String {
    std::env::var("CHUCKLINE_REPO").ok().filter(|r| !r.is_empty()).unwrap_or_else(|| DEFAULT_REPO.into())
}

pub fn target() -> String {
    let arch = std::env::consts::ARCH;
    match std::env::consts::OS {
        "macos" => format!("{arch}-apple-darwin"),
        _ => format!("{arch}-unknown-linux-musl"),
    }
}

fn parse_ver(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn newer(candidate: &str, current: &str) -> bool {
    parse_ver(candidate) > parse_ver(current)
}

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--tlsv1.2", "--max-time", "60", "-H", "User-Agent: chuckline-updater"])
        .args(args)
        .output()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

/// Latest release tag, or None if the repo has no releases yet.
pub fn latest_tag() -> Result<Option<String>, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo());
    match curl(&[&url]) {
        Ok(body) => {
            let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| format!("bad response from GitHub: {e}"))?;
            Ok(v.get("tag_name").and_then(|t| t.as_str()).map(String::from))
        }
        Err(e) if e.contains("404") => Ok(None),
        Err(e) => Err(format!("could not reach GitHub: {e}")),
    }
}

fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Staging dir next to the binary so the final rename stays on one filesystem.
fn staging(bin: &Path) -> Result<PathBuf, String> {
    let dir = bin.parent().ok_or("binary has no parent directory")?.join(format!(".chuckline-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot write to {}: {e} (is chuckline installed somewhere you can't write?)", dir.display()))?;
    Ok(dir)
}

/// Pure verification of a release artifact. Returns Ok only if every check passes.
pub fn verify_artifact(
    key: &minisign_verify::PublicKey,
    tag: &str,
    sums: &[u8],
    sig: &str,
    name: &str,
    data: &[u8],
) -> Result<(), String> {
    let sig = minisign_verify::Signature::decode(sig).map_err(|_| "malformed signature file; refusing to install".to_string())?;
    key.verify(sums, &sig, false).map_err(|e| format!("SIGNATURE CHECK FAILED for {tag} ({e}); refusing to install"))?;
    let want_comment = format!("chuckline {tag}");
    if sig.trusted_comment().trim() != want_comment {
        return Err(format!("signed comment is {:?}, expected {want_comment:?}; refusing to install", sig.trusted_comment()));
    }
    let sums = String::from_utf8_lossy(sums);
    let want = sums
        .lines()
        .find_map(|l| {
            let mut it = l.split_whitespace();
            let (h, f) = (it.next()?, it.next()?);
            (f.trim_start_matches('*') == name).then(|| h.to_lowercase())
        })
        .ok_or(format!("no {name} in the signed checksum list; this platform may not have a release build"))?;
    let got = sha256_hex(data);
    if got != want {
        return Err(format!("CHECKSUM MISMATCH for {name}: signed {want}, downloaded {got}; refusing to install"));
    }
    Ok(())
}

fn download_release(tag: &str, dir: &Path) -> Result<PathBuf, String> {
    let key = release_key()?;
    let name = format!("chuckline-{}.tar.gz", target());
    let base = format!("https://github.com/{}/releases/download/{tag}", repo());
    let sums = curl(&[&format!("{base}/SHA256SUMS")]).map_err(|e| format!("release {tag} has no SHA256SUMS ({e}); refusing to install"))?;
    let sig = curl(&[&format!("{base}/SHA256SUMS.minisig")]).map_err(|e| format!("release {tag} is not signed ({e}); refusing to install"))?;
    let data = curl(&[&format!("{base}/{name}")]).map_err(|e| format!("download failed ({name}): {e}"))?;
    verify_artifact(&key, tag, &sums, &String::from_utf8_lossy(&sig), &name, &data)?;
    println!("  signature and checksum ok");
    let tgz = dir.join(&name);
    std::fs::write(&tgz, data).map_err(|e| e.to_string())?;
    let st = Command::new("tar").arg("-xzf").arg(&tgz).arg("-C").arg(dir).arg("chuckline").status().map_err(|e| e.to_string())?;
    if !st.success() {
        return Err("could not unpack the download".into());
    }
    Ok(dir.join("chuckline"))
}

fn build_from_source(dir: &Path) -> Result<PathBuf, String> {
    let cargo = which("cargo").or_else(|| Some(util::home().join(".cargo/bin/cargo")).filter(|p| p.exists())).ok_or("cargo not found: install Rust from https://rustup.rs")?;
    let src = dir.join("src");
    println!("  cloning https://github.com/{}", repo());
    let st = Command::new("git")
        .args(["clone", "--quiet", "--depth", "1", &format!("https://github.com/{}.git", repo())])
        .arg(&src)
        .status()
        .map_err(|e| format!("git: {e}"))?;
    if !st.success() {
        return Err("git clone failed".into());
    }
    println!("  building (this takes a minute)…");
    let st = Command::new(cargo).args(["build", "--release", "--quiet"]).current_dir(&src).status().map_err(|e| e.to_string())?;
    if !st.success() {
        return Err("build failed".into());
    }
    Ok(src.join("target/release/chuckline"))
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var("PATH").ok()?.split(':').map(|d| Path::new(d).join(name)).find(|p| p.is_file())
}

fn version_of(bin: &Path) -> Option<String> {
    let o = Command::new(bin).arg("version").output().ok()?;
    String::from_utf8_lossy(&o.stdout).split_whitespace().nth(1).map(String::from)
}

/// Verify and swap in `new`, then let the new binary refresh the init script.
fn install_binary(new: &Path, bin: &Path, expect: Option<&str>) -> Result<String, String> {
    let _ = Command::new("chmod").arg("755").arg(new).status();
    if cfg!(target_os = "macos") {
        let _ = Command::new("xattr").args(["-d", "com.apple.quarantine"]).arg(new).output();
    }
    let v = version_of(new).ok_or("the new binary does not run on this machine; keeping the current one")?;
    if let Some(e) = expect {
        if parse_ver(&v) != parse_ver(e) {
            return Err(format!("downloaded binary reports version {v}, expected {e}; keeping the current one"));
        }
        if !newer(&v, env!("CARGO_PKG_VERSION")) {
            return Err(format!("refusing to downgrade from {} to {v}", env!("CARGO_PKG_VERSION")));
        }
    }
    std::fs::rename(new, bin).map_err(|e| format!("could not replace {}: {e}", bin.display()))?;
    // Older binaries don't know __post-update; that's fine, so stay quiet.
    let _ = Command::new(bin).arg("__post-update").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    Ok(v)
}

pub fn cmd_update(args: &[String]) -> i32 {
    let has = |f: &str| args.iter().any(|a| a == f);
    let current = env!("CARGO_PKG_VERSION");
    let bin = util::bin_path();
    if has("--from-source") {
        let res = staging(&bin).and_then(|dir| {
            let r = build_from_source(&dir).and_then(|new| install_binary(&new, &bin, None));
            let _ = std::fs::remove_dir_all(&dir);
            r
        });
        return finish(res, current);
    }
    println!("chuckline {current}: checking for updates…");
    let tag = match latest_tag() {
        Ok(Some(t)) => t,
        Ok(None) => {
            println!("No release has been published yet. Build the latest code with: chuckline update --from-source");
            return 0;
        }
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    if !newer(&tag, current) {
        println!("Up to date (latest release is {tag}).");
        let _ = std::fs::remove_file(notice_path());
        return 0;
    }
    if has("--check") {
        println!("Update available: {tag}. Run `chuckline update` to install it.");
        return 0;
    }
    println!("  downloading {tag} for {}", target());
    let res = staging(&bin).and_then(|dir| {
        let r = download_release(&tag, &dir).and_then(|new| install_binary(&new, &bin, Some(&tag)));
        let _ = std::fs::remove_dir_all(&dir);
        r
    });
    finish(res, current)
}

fn finish(res: Result<String, String>, old: &str) -> i32 {
    match res {
        Ok(v) => {
            let _ = std::fs::remove_file(notice_path());
            println!("Updated chuckline {old} → {v}. Your next prompt uses it.");
            println!("Release notes: https://github.com/{}/releases", repo());
            0
        }
        Err(e) => {
            eprintln!("update failed: {e}");
            1
        }
    }
}

// ---------- background check (never blocks the prompt) ----------

fn stamp_path() -> PathBuf {
    util::cache_dir().join("update-checked")
}

pub fn notice_path() -> PathBuf {
    util::cache_dir().join("update-available")
}

/// Called from the prompt: at most one stat (plus one tiny read when an update
/// is known). Spawns a detached check once a day.
pub fn prompt_hook(cfg: &crate::config::UpdateCfg) -> Option<String> {
    if !cfg.check {
        return None;
    }
    let due = std::fs::metadata(stamp_path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|e| e.as_millis() as u64 > CHECK_INTERVAL_MS)
        .unwrap_or(true);
    if due {
        let _ = util::atomic_write(&stamp_path(), util::now_ms().to_string().as_bytes());
        crate::slow::spawn_detached(&["__update-check"]);
    }
    let v = std::fs::read_to_string(notice_path()).ok()?;
    let v = v.trim();
    (newer(v, env!("CARGO_PKG_VERSION"))).then(|| format!("⬆ {v}: chuckline update"))
}

/// `chuckline __update-check` (detached).
pub fn background_check() -> i32 {
    let (cfg, _) = crate::config::load();
    let Ok(Some(tag)) = latest_tag() else { return 0 };
    if !newer(&tag, env!("CARGO_PKG_VERSION")) {
        let _ = std::fs::remove_file(notice_path());
        return 0;
    }
    if cfg.update.auto_install {
        let bin = util::bin_path();
        if let Ok(dir) = staging(&bin) {
            let ok = download_release(&tag, &dir).and_then(|new| install_binary(&new, &bin, Some(&tag))).is_ok();
            let _ = std::fs::remove_dir_all(&dir);
            if ok {
                return 0;
            }
        }
    }
    let _ = util::atomic_write(&notice_path(), tag.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    const SUMS: &[u8] = include_bytes!("../tests/fixtures/update/SHA256SUMS");
    const DATA: &[u8] = include_bytes!("../tests/fixtures/update/artifact.bin");
    const GOOD: &str = include_str!("../tests/fixtures/update/good.minisig");
    const ATTACKER_SIG: &str = include_str!("../tests/fixtures/update/attacker.minisig");
    const OLD_TAG: &str = include_str!("../tests/fixtures/update/oldtag.minisig");
    const NAME: &str = "chuckline-test.tar.gz";

    fn key(s: &str) -> minisign_verify::PublicKey {
        minisign_verify::PublicKey::decode(s.trim()).unwrap()
    }
    fn test_key() -> minisign_verify::PublicKey {
        key(include_str!("../tests/fixtures/update/test.pub"))
    }

    #[test]
    fn accepts_correctly_signed_release() {
        assert!(verify_artifact(&test_key(), "v9.9.9", SUMS, GOOD, NAME, DATA).is_ok());
    }

    #[test]
    fn rejects_tampered_binary() {
        let mut bad = DATA.to_vec();
        bad[0] ^= 1;
        let e = verify_artifact(&test_key(), "v9.9.9", SUMS, GOOD, NAME, &bad).unwrap_err();
        assert!(e.contains("CHECKSUM MISMATCH"), "{e}");
    }

    #[test]
    fn rejects_tampered_checksum_list() {
        // attacker swaps in the hash of their own binary
        let evil = String::from_utf8_lossy(SUMS).replacen(&sha256_hex(DATA), &sha256_hex(b"evil"), 1);
        let e = verify_artifact(&test_key(), "v9.9.9", evil.as_bytes(), GOOD, NAME, b"evil").unwrap_err();
        assert!(e.contains("SIGNATURE CHECK FAILED"), "{e}");
    }

    #[test]
    fn rejects_signature_from_another_key() {
        let e = verify_artifact(&test_key(), "v9.9.9", SUMS, ATTACKER_SIG, NAME, DATA).unwrap_err();
        assert!(e.contains("SIGNATURE CHECK FAILED"), "{e}");
    }

    #[test]
    fn rejects_replayed_old_signature_for_new_tag() {
        let e = verify_artifact(&test_key(), "v9.9.9", SUMS, OLD_TAG, NAME, DATA).unwrap_err();
        assert!(e.contains("signed comment"), "{e}");
    }

    #[test]
    fn rejects_missing_platform_and_garbage_signature() {
        assert!(verify_artifact(&test_key(), "v9.9.9", SUMS, GOOD, "chuckline-nope.tar.gz", DATA).is_err());
        assert!(verify_artifact(&test_key(), "v9.9.9", SUMS, "not a signature", NAME, DATA).is_err());
    }

    #[test]
    fn placeholder_key_fails_closed() {
        assert!(minisign_verify::PublicKey::decode("untrusted comment: NO RELEASE KEY CONFIGURED YET").is_err());
    }

    #[test]
    fn version_ordering() {
        assert!(newer("v0.2.0", "0.1.9"));
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(!newer("v0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
    }
}
