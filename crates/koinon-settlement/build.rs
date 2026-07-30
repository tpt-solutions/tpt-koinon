fn main() {
    if std::env::var("SKIP_TELOS").is_ok() {
        println!("cargo:warning=Skipping tpt-telos verification (SKIP_TELOS=1)");
        return;
    }

    let telos_bin = std::env::var("TELOS_BIN").unwrap_or_else(|_| "tpt-telos".to_string());

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let mut telos_dir = std::path::PathBuf::from(&manifest_dir);
    loop {
        let cargo_toml = telos_dir.join("Cargo.toml");
        if cargo_toml.exists() {
            if let Ok(content) = std::fs::read_to_string(&cargo_toml) {
                if content.contains("[workspace]") {
                    telos_dir = telos_dir.join("settlement").join("telos");
                    break;
                }
            }
        }
        if !telos_dir.pop() {
            println!("cargo:warning=Could not find workspace root from {}", manifest_dir);
            return;
        }
    }

    if !telos_dir.exists() {
        println!("cargo:warning=Telos specs directory not found at: {:?}", telos_dir);
        return;
    }

    let entries = match std::fs::read_dir(&telos_dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().map(|e| e == "telos").unwrap_or(false) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }

    let output = std::process::Command::new(&telos_bin)
        .arg("--version")
        .output();

    match output {
        Ok(out) => {
            let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
            println!("cargo:warning=tpt-telos {version} found — verifying specs...");

            for entry in std::fs::read_dir(&telos_dir).unwrap().flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "telos").unwrap_or(false) {
                    let result = std::process::Command::new(&telos_bin)
                        .arg("verify")
                        .arg(&path)
                        .output();

                    match result {
                        Ok(out) if out.status.success() => {
                            println!("cargo:warning=  ✓ {} passed", path.file_name().unwrap().to_string_lossy());
                        }
                        Ok(out) => {
                            let stderr = String::from_utf8_lossy(&out.stderr);
                            eprintln!("  ✗ {} FAILED", path.file_name().unwrap().to_string_lossy());
                            eprintln!("    {}", stderr.lines().next().unwrap_or("unknown error"));
                            std::process::exit(1);
                        }
                        Err(e) => {
                            println!("cargo:warning=  ! {} error: {}", path.file_name().unwrap().to_string_lossy(), e);
                        }
                    }
                }
            }
        }
        Err(_) => {
            println!("cargo:warning=tpt-telos not found on PATH — skipping formal verification");
            println!("cargo:warning=Install with: cargo install tpt-telos");
            println!("cargo:warning=Set TELOS_BIN=/path/to/tpt-telos or SKIP_TELOS=1");
        }
    }
}
