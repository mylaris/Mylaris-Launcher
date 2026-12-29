use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, exit};
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=.env");
    println!("cargo::rerun-if-env-changed=CURSEFORGE_API_KEY");
    println!("cargo::rerun-if-changed=java/gradle");
    println!("cargo::rerun-if-changed=java/src");
    println!("cargo::rerun-if-changed=java/build.gradle.kts");
    println!("cargo::rerun-if-changed=java/settings.gradle.kts");
    println!("cargo::rerun-if-changed=java/gradle.properties");

    set_env();
    generate_cf_builtin_key();
    build_java_jars();
}

fn set_env() {
    for (var_name, var_value) in
        dotenvy::dotenv_iter().into_iter().flatten().flatten()
    {
        if var_name == "DATABASE_URL" {
            // The sqlx database URL is a build-time detail that should not be exposed to the crate
            continue;
        }

        println!("cargo::rustc-env={var_name}={var_value}");
    }
}

fn generate_cf_builtin_key() {
    const MASK: [u8; 16] = [
        0x5A, 0xC3, 0x19, 0x8E, 0x47, 0xB2, 0xD5, 0x31, 0x6F, 0xA4, 0x28, 0x9B,
        0xE1, 0x0D, 0x74, 0xF6,
    ];
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let key = env::var("CURSEFORGE_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let encoded_bytes: Vec<u8> = match key {
        Some(k) => k
            .bytes()
            .enumerate()
            .map(|(i, b)| b ^ MASK[i % MASK.len()])
            .collect(),
        None => Vec::new(),
    };

    let mask_literal = MASK
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(", ");
    let enc_literal = encoded_bytes
        .iter()
        .map(|b| format!("0x{b:02X}"))
        .collect::<Vec<_>>()
        .join(", ");

    let content = format!(
        "const CF_BUILTIN_KEY_MASK: [u8; 16] = [{mask_literal}];\nconst CF_BUILTIN_KEY_ENC: &[u8] = &[{enc_literal}];\n"
    );
    fs::write(out_dir.join("cf_builtin_key.rs"), content)
        .expect("Failed to write cf_builtin_key.rs");
}

fn build_java_jars() {
    let out_dir =
        dunce::canonicalize(PathBuf::from(env::var_os("OUT_DIR").unwrap()))
            .unwrap();

    println!(
        "cargo::rustc-env=JAVA_JARS_DIR={}",
        out_dir.join("java/libs").display()
    );

    let gradle_path = fs::canonicalize(
        #[cfg(target_os = "windows")]
        "java\\gradlew.bat",
        #[cfg(not(target_os = "windows"))]
        "java/gradlew",
    )
    .unwrap();

    let mut build_dir_str = OsString::from("-Dorg.gradle.project.buildDir=");
    build_dir_str.push(out_dir.join("java"));
    let exit_status = Command::new(gradle_path)
        .arg(build_dir_str)
        .arg("build")
        .arg("--no-daemon")
        .arg("--console=rich")
        .current_dir(dunce::canonicalize("java").unwrap())
        .status()
        .expect("Failed to wait on Gradle build");

    if !exit_status.success() {
        println!("cargo::error=Gradle build failed with {exit_status}");
        exit(exit_status.code().unwrap_or(1));
    }
}
