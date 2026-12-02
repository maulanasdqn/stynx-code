#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingSystem {
    Linux,
    MacOs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Architecture {
    X86_64,
    Aarch64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub os: OperatingSystem,
    pub arch: Architecture,
}

impl Platform {
    pub fn parse_uname(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let os = parse_os(words.next()?)?;
        let arch = parse_arch(words.next()?)?;
        Some(Self { os, arch })
    }

    pub fn find_local() -> Option<Self> {
        let os = parse_os(std::env::consts::OS)?;
        let arch = parse_arch(std::env::consts::ARCH)?;
        Some(Self { os, arch })
    }

    pub fn target_triple(self) -> &'static str {
        match (self.os, self.arch) {
            (OperatingSystem::Linux, Architecture::X86_64) => "x86_64-unknown-linux-musl",
            (OperatingSystem::Linux, Architecture::Aarch64) => "aarch64-unknown-linux-musl",
            (OperatingSystem::MacOs, Architecture::X86_64) => "x86_64-apple-darwin",
            (OperatingSystem::MacOs, Architecture::Aarch64) => "aarch64-apple-darwin",
        }
    }

    pub fn label(self) -> &'static str {
        match (self.os, self.arch) {
            (OperatingSystem::Linux, Architecture::X86_64) => "Linux x64",
            (OperatingSystem::Linux, Architecture::Aarch64) => "Linux ARM64",
            (OperatingSystem::MacOs, Architecture::X86_64) => "macOS Intel",
            (OperatingSystem::MacOs, Architecture::Aarch64) => "macOS Apple silicon",
        }
    }
}

fn parse_os(name: &str) -> Option<OperatingSystem> {
    match name.to_ascii_lowercase().as_str() {
        "linux" => Some(OperatingSystem::Linux),
        "darwin" | "macos" => Some(OperatingSystem::MacOs),
        _ => None,
    }
}

fn parse_arch(name: &str) -> Option<Architecture> {
    match name.to_ascii_lowercase().as_str() {
        "x86_64" | "amd64" => Some(Architecture::X86_64),
        "aarch64" | "arm64" => Some(Architecture::Aarch64),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_uname_maps_to_a_musl_or_darwin_target() {
        let pi = Platform::parse_uname("Linux aarch64\n").map(Platform::target_triple);
        assert_eq!(pi, Some("aarch64-unknown-linux-musl"));
        let mac = Platform::parse_uname("Darwin arm64").map(Platform::target_triple);
        assert_eq!(mac, Some("aarch64-apple-darwin"));
        assert!(Platform::parse_uname("Linux armv7l").is_none());
        assert!(Platform::parse_uname("FreeBSD amd64").is_none());
        assert!(Platform::find_local().is_some());
    }
}
