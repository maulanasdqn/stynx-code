use std::path::PathBuf;

pub fn get_shell_args(shell: &str) -> &'static [&'static str] {
    let name = shell.rsplit(['/', '\\']).next().unwrap_or(shell).to_ascii_lowercase();
    match name.trim_end_matches(".exe") {
        "cmd" => &[],
        "powershell" | "pwsh" => &["-NoLogo", "-NoExit"],
        "nu" => &["--login", "--interactive"],
        "bash" | "rbash" | "zsh" | "fish" | "sh" | "dash" | "ksh" => &["-l", "-i"],
        _ => &[],
    }
}

pub fn detect_shell() -> String {
    if cfg!(windows) {
        std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into())
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
    }
}

pub fn create_zsh_keys_dir(shell: &str, id: u32) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") || !shell.ends_with("zsh") {
        return None;
    }
    let dir = std::env::temp_dir().join(format!("stynx-zdot-{}-{id}", std::process::id()));
    std::fs::create_dir_all(&dir).ok()?;
    let env = format!(
        "STYNX_ZDOTDIR=\"{dir}\"\n[[ -f \"$HOME/.zshenv\" ]] && source \"$HOME/.zshenv\"\nif [[ -n \"$ZDOTDIR\" && \"$ZDOTDIR\" != \"$STYNX_ZDOTDIR\" ]]; then STYNX_USER_ZDOTDIR=\"$ZDOTDIR\"; else STYNX_USER_ZDOTDIR=\"$HOME\"; fi\nZDOTDIR=\"$STYNX_ZDOTDIR\"\n[[ \"$STYNX_USER_ZDOTDIR\" != \"$HOME\" && -f \"$STYNX_USER_ZDOTDIR/.zshenv\" ]] && source \"$STYNX_USER_ZDOTDIR/.zshenv\"\nZDOTDIR=\"$STYNX_ZDOTDIR\"\n",
        dir = dir.display()
    );
    let user_file = |name: &str| format!("[[ -f \"$STYNX_USER_ZDOTDIR/{name}\" ]] && source \"$STYNX_USER_ZDOTDIR/{name}\"\n");
    let profile = user_file(".zprofile");
    let login = user_file(".zlogin");
    let rc = format!(
        "ZDOTDIR=\"$STYNX_USER_ZDOTDIR\"\n{}bindkey '^?' backward-delete-char\nbindkey '^H' backward-delete-char\nbindkey '^[[3~' delete-char\n",
        user_file(".zshrc")
    );
    std::fs::write(dir.join(".zshenv"), env).ok()?;
    std::fs::write(dir.join(".zprofile"), profile).ok()?;
    std::fs::write(dir.join(".zshrc"), rc).ok()?;
    std::fs::write(dir.join(".zlogin"), login).ok()?;
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_login_flags_per_shell() {
        for shell in ["/bin/zsh", "/bin/bash", "/usr/bin/fish"] {
            assert_eq!(get_shell_args(shell), ["-l", "-i"]);
        }
        assert_eq!(get_shell_args("C:\\PowerShell\\pwsh.exe"), ["-NoLogo", "-NoExit"]);
        assert!(get_shell_args("cmd.exe").is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn test_zsh_wrapper_loads_user_env_and_rc() {
        let home = tempfile::tempdir().expect("the test folder exists");
        std::fs::write(home.path().join(".zshenv"), "export ZSH=/tmp/ohmy\n").expect("the test writes .zshenv");
        std::fs::write(home.path().join(".zshrc"), "echo \"rc:$ZSH\"\n").expect("the test writes .zshrc");
        let dir = create_zsh_keys_dir("/bin/zsh", 9001).expect("the zsh folder exists");
        let out = std::process::Command::new("/bin/zsh")
            .args(["-l", "-i", "-c", "true"])
            .env("HOME", home.path())
            .env("ZDOTDIR", &dir)
            .output()
            .expect("zsh did not start. Check that /bin/zsh exists");
        let _ = std::fs::remove_dir_all(dir);
        assert!(String::from_utf8_lossy(&out.stdout).contains("rc:/tmp/ohmy"), "{:?}", out);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod real_home {
    #[test]
    #[ignore = "uses the developer's real zsh config"]
    fn test_real_zsh_config_loads_cleanly() {
        let dir = super::create_zsh_keys_dir("/bin/zsh", 9002).expect("the zsh folder exists");
        let out = std::process::Command::new("/bin/zsh")
            .args(["-l", "-i", "-c", "echo ZSH=$ZSH"])
            .env("ZDOTDIR", &dir)
            .output()
            .expect("zsh did not start. Check that /bin/zsh exists");
        let _ = std::fs::remove_dir_all(dir);
        let stderr = String::from_utf8_lossy(&out.stderr);
        println!("stdout: {}\nstderr: {stderr}", String::from_utf8_lossy(&out.stdout));
        assert!(!stderr.contains("no such file or directory"), "{stderr}");
    }
}
