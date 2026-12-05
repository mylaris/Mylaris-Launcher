use std::env;
use std::fs;
use std::process::{Command, exit};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    for arg in &args {
        if arg.to_ascii_lowercase().ends_with(".rc")
            && let Ok(content) = fs::read_to_string(arg)
            && (content.contains(r"\\\\?\\") || content.contains(r"\\?\"))
        {
            let cleaned = content
                .replace(r"\\\\?\\", "")
                .replace(r"\\?\", "");
            let _ = fs::write(arg, cleaned);
        }
    }
    let status = Command::new(r"C:\Program Files\LLVM\bin\llvm-rc.exe")
        .args(&args)
        .status()
        .expect("failed to execute llvm-rc.exe");
    exit(status.code().unwrap_or(1));
}
