//! Compares versions such as 3.0.0 to find updates.

/// Ordered by major, minor and patch.
type Version = (u32, u32, u32);

fn parse(text: &str) -> Option<Version> {
    let mut parts = text.trim().split('.').map(|part| part.parse().ok());
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// Whether the latest version is newer. Something that is not a version never is.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse(latest), parse(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_newer_versions() {
        for latest in ["3.0.1", "3.1.0", "3.10.0", "4.0.0"] {
            assert!(is_newer(latest, "3.0.0"));
        }
        assert!(is_newer("3.10.0", "3.9.2"));

        for other in ["3.0.0", "2.55.0", "", "3.1", "3.1.0.0", "v3.1.0", "new"] {
            assert!(!is_newer(other, "3.0.0"));
        }
    }

    #[test]
    fn own_version_is_understood() {
        assert!(parse(env!("CARGO_PKG_VERSION")).is_some());
    }
}
