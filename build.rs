use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

const API_URL: &str = "https://corefork.telegram.org/bots/api.json";
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

fn main() {
    if let Err(error) = run() {
        eprintln!("surfgram-codegen: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let schema = schema_path();
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    sync(API_URL, &schema)?;

    println!("cargo:rerun-if-env-changed=SURFGRAM_API_JSON");
    println!("cargo:rerun-if-env-changed=SURFGRAM_OFFLINE");
    println!("cargo:rerun-if-changed={}", schema.display());

    match env::var("CARGO_PKG_NAME")?.as_str() {
        "surfgram" => surfgram_codegen::generate_api(&schema, &out_dir)?,
        "surfgram-macros" => surfgram_codegen::generate_macros(&schema, &out_dir)?,
        package => return Err(format!("unexpected package {package:?}").into()),
    }

    Ok(())
}

fn schema_path() -> PathBuf {
    env::var_os("SURFGRAM_API_JSON")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".surfgram").join("api.json"))
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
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

    // Never replace a good schema with an HTML error page, proxy login page or
    // truncated response.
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
    // A unique temporary file avoids clashing with concurrent builds sharing the
    // same schema directory. The rename is atomic on the same filesystem.
    let tmp = path.with_extension(format!("json.tmp.{}", std::process::id()));

    fs::write(&tmp, body)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(error) => {
            // On Windows the destination may already exist, and on some
            // platforms it may be locked by another build. A direct write is a
            // safe fallback for a JSON cache file.
            let fallback = fs::write(path, body);
            let _ = fs::remove_file(&tmp);
            fallback.map_err(|_| error)
        }
    }
}
