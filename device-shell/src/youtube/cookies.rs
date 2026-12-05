//! Netscape cookie file handling (`~/.config/blink/youtube/cookies.txt`).
//!
//! Security invariants:
//! - Cookie contents are NEVER printed, logged, or included in `Debug` output.
//! - The file is expected to have `0600` permissions on Unix; if created or
//!   repaired by us, we enforce `0600` (owner read/write only).

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Loaded cookie state without exposing secrets in debug formatting.
#[derive(Clone, PartialEq, Eq)]
pub struct LoadedCookies {
    pub path: PathBuf,
    raw_netscape: String,
    pub cookie_count: usize,
    pub has_auth_cookie: bool,
    pub permissions_ok: bool,
}

impl fmt::Debug for LoadedCookies {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoadedCookies")
            .field("path", &self.path)
            .field("cookie_count", &self.cookie_count)
            .field("has_auth_cookie", &self.has_auth_cookie)
            .field("permissions_ok", &self.permissions_ok)
            .field("raw_netscape", &"<REDACTED>")
            .finish()
    }
}

impl LoadedCookies {
    /// Returns the raw Netscape cookie text for passing to `rustypipe`.
    /// Never log or display the returned string.
    pub fn as_netscape_str(&self) -> &str {
        &self.raw_netscape
    }
}

/// Summary status safe to expose to the UI and Settings > Accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CookieStatus {
    /// Valid cookie file with YouTube session cookies present.
    SignedIn {
        path: PathBuf,
        cookie_count: usize,
    },
    /// Cookie file exists but has no recognizable YouTube session cookies.
    InvalidOrEmpty {
        path: PathBuf,
        reason: String,
    },
    /// No cookie file present yet.
    SignedOut {
        path: PathBuf,
    },
}

/// Returns `~/.config/blink/youtube/cookies.txt` (or `$BLINK_YOUTUBE_COOKIES` if set).
pub fn default_cookies_path() -> PathBuf {
    if let Ok(custom) = std::env::var("BLINK_YOUTUBE_COOKIES")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config/blink/youtube/cookies.txt")
}

/// Parses and validates Netscape cookie file contents without exposing values.
/// Returns `(total_youtube_cookies, has_session_auth_cookie)`.
pub fn inspect_netscape_cookies(contents: &str) -> (usize, bool) {
    let mut total = 0usize;
    let mut has_auth = false;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        // `#HttpOnly_` is a standard Netscape prefix used by yt-dlp / browser exporters.
        let effective = if let Some(rest) = line.strip_prefix("#HttpOnly_") {
            rest
        } else if line.starts_with('#') {
            continue;
        } else {
            line
        };

        let mut cols = effective.split('\t');
        let Some(domain) = cols.next() else { continue };
        let Some(_flag) = cols.next() else { continue };
        let Some(_path) = cols.next() else { continue };
        let Some(_secure) = cols.next() else { continue };
        let Some(_expiry) = cols.next() else { continue };
        let Some(name) = cols.next() else { continue };
        let Some(value) = cols.next() else { continue };

        let domain_lc = domain.to_ascii_lowercase();
        if (domain_lc.contains("youtube.com") || domain_lc.contains("google.com"))
            && !name.is_empty()
            && !value.is_empty()
        {
            total += 1;
            if matches!(
                name,
                "SAPISID"
                    | "__Secure-3PAPISID"
                    | "__Secure-1PAPISID"
                    | "SID"
                    | "__Secure-3PSID"
                    | "__Secure-1PSID"
                    | "LOGIN_INFO"
            ) {
                has_auth = true;
            }
        }
    }

    (total, has_auth)
}

/// Checks Unix file mode is `0600` (or stricter, e.g. `0400`) and fixes overly
/// permissive modes (`0644`, `0666`, etc.) to `0600` when possible.
#[cfg(unix)]
pub fn ensure_private_permissions(path: &Path) -> Result<bool, std::io::Error> {
    use std::os::unix::fs::PermissionsExt;
    let meta = fs::metadata(path)?;
    let mode = meta.permissions().mode() & 0o777;
    if mode & 0o177 != 0 {
        let mut perms = meta.permissions();
        perms.set_mode(0o600);
        fs::set_permissions(path, perms)?;
        let after = fs::metadata(path)?.permissions().mode() & 0o777;
        return Ok((after & 0o177) == 0);
    }
    Ok(true)
}

#[cfg(not(unix))]
pub fn ensure_private_permissions(_path: &Path) -> Result<bool, std::io::Error> {
    Ok(true)
}

/// Writes a Netscape cookie file safely with `0600` permissions on Unix.
#[allow(dead_code)]
pub fn write_cookies_0600(path: &Path, contents: &str) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let tmp = path.with_extension("txt.tmp");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(contents.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        ensure_private_permissions(path)?;
    }
    #[cfg(not(unix))]
    {
        fs::write(path, contents)?;
    }
    Ok(())
}

/// Reads cookies from `path` if present, tightening permissions to `0600`.
pub fn load_cookies_from(path: &Path) -> (CookieStatus, Option<LoadedCookies>) {
    if !path.exists() {
        return (
            CookieStatus::SignedOut {
                path: path.to_path_buf(),
            },
            None,
        );
    }

    let permissions_ok = match ensure_private_permissions(path) {
        Ok(ok) => ok,
        Err(err) => {
            return (
                CookieStatus::InvalidOrEmpty {
                    path: path.to_path_buf(),
                    reason: format!("permission error: {err}"),
                },
                None,
            );
        }
    };

    let raw = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) => {
            return (
                CookieStatus::InvalidOrEmpty {
                    path: path.to_path_buf(),
                    reason: format!("read error: {err}"),
                },
                None,
            );
        }
    };

    let (count, has_auth) = inspect_netscape_cookies(&raw);
    if count == 0 || !has_auth {
        return (
            CookieStatus::InvalidOrEmpty {
                path: path.to_path_buf(),
                reason: "no active YouTube session cookies found".to_owned(),
            },
            None,
        );
    }

    let loaded = LoadedCookies {
        path: path.to_path_buf(),
        raw_netscape: raw,
        cookie_count: count,
        has_auth_cookie: has_auth,
        permissions_ok,
    };
    (
        CookieStatus::SignedIn {
            path: path.to_path_buf(),
            cookie_count: count,
        },
        Some(loaded),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn temp_cookie_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("blink_test_cookies_{}_{}.txt", std::process::id(), name))
    }

    #[test]
    fn netscape_parser_recognizes_httponly_and_auth_cookies() {
        let sample = "\
# Netscape HTTP Cookie File
.youtube.com\tTRUE\t/\tTRUE\t1893456000\tVISITOR_INFO1_LIVE\tabcdef
#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t1893456000\t__Secure-3PAPISID\tsecret_token_value_123
.example.com\tTRUE\t/\tFALSE\t1893456000\tOTHER\txyz
";
        let (count, has_auth) = inspect_netscape_cookies(sample);
        assert_eq!(count, 2);
        assert!(has_auth);
    }

    #[test]
    fn debug_output_never_logs_cookie_secrets() {
        let path = temp_cookie_path("redact");
        let secret = "SUPER_SECRET_COOKIE_TOKEN_987654321";
        let body = format!(
            "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t1893456000\tSAPISID\t{secret}\n"
        );
        write_cookies_0600(&path, &body).unwrap();

        let (status, loaded) = load_cookies_from(&path);
        assert!(matches!(status, CookieStatus::SignedIn { cookie_count: 1, .. }));
        let loaded = loaded.unwrap();
        let dbg = format!("{loaded:?}");
        assert!(!dbg.contains(secret), "Debug leaked secret: {dbg}");
        assert!(dbg.contains("<REDACTED>"));

        #[cfg(unix)]
        {
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn tightens_permissive_file_mode_to_0600() {
        let path = temp_cookie_path("perms");
        let body = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t1893456000\tSID\tsid_val\n";
        fs::write(&path, body).unwrap();
        #[cfg(unix)]
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        let (status, loaded) = load_cookies_from(&path);
        assert!(matches!(status, CookieStatus::SignedIn { .. }));
        assert!(loaded.unwrap().permissions_ok);

        #[cfg(unix)]
        {
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_file(&path);
    }
}
