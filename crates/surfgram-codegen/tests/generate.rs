use std::path::PathBuf;

fn schema() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let path = PathBuf::from(home).join(".surfgram").join("api.json");
    path.exists().then_some(path)
}

#[test]
fn generates_from_cached_schema() {
    let Some(schema) = schema() else {
        eprintln!("skip: no cached api.json");
        return;
    };
    let out = std::env::temp_dir().join("surfgram-codegen-test");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    surfgram_codegen::generate_api(&schema, &out).unwrap();
    assert!(out.join("api.rs").exists());
    assert!(out.join("api/methods/send_message.rs").exists());
}
