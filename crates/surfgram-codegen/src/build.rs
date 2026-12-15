use std::{
    env,
    error::Error,
    fs, io,
    path::{Path, PathBuf},
};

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

    // Default to the committed schema snapshot for reproducible builds.
    // A separate automation updates crates/surfgram-codegen/api.json.
    bundled_schema(out_dir)
}

fn bundled_schema(out_dir: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("api.json");
    println!("cargo:rerun-if-changed={}", bundled.display());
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
