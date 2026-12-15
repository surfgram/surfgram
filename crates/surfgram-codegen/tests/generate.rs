use std::path::PathBuf;

fn schema() -> PathBuf {
    if let Some(path) = std::env::var_os("SURFGRAM_API_JSON") {
        return PathBuf::from(path);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("api.json")
}

#[test]
fn generates_from_bundled_schema() {
    let schema = schema();
    assert!(schema.exists(), "schema not found at {}", schema.display());
    let out = std::env::temp_dir().join(format!("surfgram-codegen-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    surfgram_codegen::generate_api(&schema, &out).unwrap();
    assert!(out.join("api.rs").exists());
    assert!(out.join("api/methods/send_message.rs").exists());
}
