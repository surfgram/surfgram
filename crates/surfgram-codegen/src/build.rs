use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

const API_URL: &str = "https://corefork.telegram.org/bots/api.json";
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

pub fn run() {
    if let Err(error) = try_run() {
        eprintln!("surfgram-build: {error}");
        std::process::exit(1);
    }
}

fn try_run() -> Result<(), Box<dyn Error>> {
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let schema = resolve_schema(&out_dir)?;

    println!("cargo:rerun-if-env-changed=SURFGRAM_API_JSON");
    println!("cargo:rerun-if-env-changed=SURFGRAM_OFFLINE");
    println!("cargo:rerun-if-env-changed=DOCS_RS");
    println!("cargo:rerun-if-changed={}", schema.display());

    match env::var("CARGO_PKG_NAME")?.as_str() {
        "surfgram-core" => crate::generate_api(&schema, &out_dir)?,
        "surfgram-testing" => crate::generate_testing(&schema, &out_dir)?,
        "surfgram-derive" => crate::generate_macros(&schema, &out_dir)?,
        "surfgram-macro-kit" => crate::generate_triggers(&schema, &out_dir)?,
        other => return Err(format!("unexpected package {other:?}").into()),
    }

    Ok(())
}

fn resolve_schema(out_dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if let Some(path) = env::var_os("SURFGRAM_API_JSON") {
        let path = PathBuf::from(path);
        if valid_schema(&path) {
            return Ok(path);
        }
        return Err(format!(
            "SURFGRAM_API_JSON points to an invalid Bot API schema: {}",
            path.display()
        )
        .into());
    }

    if is_docs_rs() {
        return bundled_schema(out_dir);
    }

    let cache = cache_path();
    match sync(API_URL, &cache) {
        Ok(()) => Ok(cache),
        Err(error) if valid_schema(&cache) => {
            println!("cargo:warning=failed to update schema ({error}), using existing copy");
            Ok(cache)
        }
        Err(error) => {
            println!(
                "cargo:warning=failed to prepare cached schema ({error}), trying bundled copy"
            );
            bundled_schema(out_dir)
        }
    }
}

fn bundled_schema(out_dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("api.json");
    if valid_schema(&bundled) {
        let path = out_dir.join("api.json");
        let bytes = fs::read(&bundled)?;
        if !is_unchanged(&path, &bytes)? {
            write_atomic(&path, &bytes)?;
        }
        return Ok(path);
    }

    Err("no Bot API schema available (no cached schema, no network access, and no bundled api.json)".into())
}

fn cache_path() -> PathBuf {
    home_dir().join(".surfgram").join("api.json")
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn is_docs_rs() -> bool {
    env::var_os("DOCS_RS").is_some()
}

fn offline() -> bool {
    matches!(
        env::var("SURFGRAM_OFFLINE").as_deref(),
        Ok("1") | Ok("true") | Ok("yes")
    )
}

fn sync(url: &str, path: &Path) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }

    if offline() {
        if valid_schema(path) {
            return Ok(());
        }
        return Err(format!(
            "SURFGRAM_OFFLINE is set but no valid Bot API schema exists at {}",
            path.display()
        )
        .into());
    }

    let body = match fetch_schema(url) {
        Ok(body) => body,
        Err(error) if valid_schema(path) => {
            println!("cargo:warning=failed to update schema ({error}), using existing copy");
            return Ok(());
        }
        Err(error) => return Err(error),
    };

    if is_unchanged(path, body.as_bytes())? {
        return Ok(());
    }

    write_atomic(path, body.as_bytes())?;
    Ok(())
}

fn fetch_schema(url: &str) -> Result<String, Box<dyn Error>> {
    let body = ureq::get(url)
        .timeout(FETCH_TIMEOUT)
        .set(
            "User-Agent",
            concat!("surfgram-build/", env!("CARGO_PKG_VERSION")),
        )
        .set("Accept-Encoding", "identity")
        .call()?
        .into_string()?;

    serde_json::from_str::<serde_json::Value>(&body)
        .map_err(|e| format!("downloaded Bot API schema is not valid JSON: {e}"))?;

    Ok(body)
}

fn valid_schema(path: &Path) -> bool {
    fs::read_to_string(path)
        .ok()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .is_some()
}

fn is_unchanged(path: &Path, body: &[u8]) -> io::Result<bool> {
    match fs::read(path) {
        Ok(current) => Ok(current == body),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn write_atomic(path: &Path, body: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));
    fs::write(&tmp, body)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            let fallback = fs::write(path, body);
            let _ = fs::remove_file(&tmp);
            fallback.map_err(|_| error)
        }
    }
}
