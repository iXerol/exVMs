use std::sync::OnceLock;

const TABLE: &str = "/System/Applications/VoiceMemos.app/Contents/Resources/Localizable.loctable";
type Pattern = (String, String);

fn patterns() -> &'static [Pattern] {
    static PATTERNS: OnceLock<Vec<Pattern>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let mut patterns = Vec::new();
        if let Ok(bytes) = std::fs::read(TABLE) {
            for (key, value) in localized_values(&bytes) {
                let pair = if key == "RECORDING_COPY_SUFFIX" {
                    ("", value.as_str())
                } else if let Some(pair) = ["%@", "%[tt]@", "%1$@"]
                    .iter()
                    .find_map(|token| value.split_once(token))
                {
                    pair
                } else {
                    continue;
                };
                if !pair.0.is_empty() || !pair.1.is_empty() {
                    patterns.push((pair.0.to_owned(), pair.1.to_owned()));
                }
            }
        }
        // Prefer "_副本" over "副本" and " - copie" over " copie".
        patterns.sort_unstable();
        patterns.dedup();
        patterns.sort_by_key(|(a, b)| std::cmp::Reverse(a.len() + b.len()));
        patterns
    })
}

pub(crate) fn original(title: &str) -> Option<&str> {
    let numbered = title.rsplit_once(' ').and_then(|(base, n)| {
        (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(base)
    });
    for (prefix, suffix) in patterns() {
        // A trailing number may belong to a prefix-only title ("Copia de Song 2").
        let candidate = if suffix.is_empty() {
            title
        } else {
            numbered.unwrap_or(title)
        };
        if let Some(base) = candidate
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
            && !base.trim().is_empty()
        {
            return Some(base);
        }
    }
    None
}

// Read every language, independent of the Mac's preferred languages. Only the
// two string values per locale escape the lifetime of the immutable plist.
fn localized_values(bytes: &[u8]) -> Vec<(&'static str, String)> {
    use core_foundation_sys::{base::*, data::*, dictionary::*, propertylist::*, string::*};
    use std::ptr::{null, null_mut};
    let mut result = Vec::new();
    // SAFETY: check CF types before casting, retain the root while borrowing
    // dictionary entries, and release each object returned by a Create call.
    unsafe {
        let data = CFDataCreate(null(), bytes.as_ptr(), bytes.len() as CFIndex);
        if data.is_null() {
            return result;
        }
        let root = CFPropertyListCreateWithData(null(), data, 0, null_mut(), null_mut());
        CFRelease(data.cast());
        if root.is_null() {
            return result;
        }
        if CFGetTypeID(root) == CFDictionaryGetTypeID() {
            let mut locales = vec![null(); CFDictionaryGetCount(root.cast()) as usize];
            CFDictionaryGetKeysAndValues(root.cast(), null_mut(), locales.as_mut_ptr());
            for (key, name) in [
                ("RECORDING_COPY_FORMAT", c"RECORDING_COPY_FORMAT"),
                ("RECORDING_COPY_SUFFIX", c"RECORDING_COPY_SUFFIX"),
            ] {
                let field = CFStringCreateWithCString(null(), name.as_ptr(), kCFStringEncodingUTF8);
                if field.is_null() {
                    continue;
                }
                for &locale in &locales {
                    if CFGetTypeID(locale) != CFDictionaryGetTypeID() {
                        continue;
                    }
                    let value = CFDictionaryGetValue(locale.cast(), field.cast());
                    if value.is_null() || CFGetTypeID(value) != CFStringGetTypeID() {
                        continue;
                    }
                    let mut buf = [0; 256];
                    if CFStringGetCString(
                        value.cast(),
                        buf.as_mut_ptr(),
                        buf.len() as CFIndex,
                        kCFStringEncodingUTF8,
                    ) != 0
                    {
                        result.push((
                            key,
                            std::ffi::CStr::from_ptr(buf.as_ptr())
                                .to_string_lossy()
                                .into_owned(),
                        ));
                    }
                }
                CFRelease(field.cast());
            }
        }
        CFRelease(root);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_installed_copy_format_round_trips() {
        let values = localized_values(&std::fs::read(TABLE).unwrap());
        assert!(!values.is_empty());
        for (key, value) in values {
            let title = if key == "RECORDING_COPY_SUFFIX" {
                format!("Sample{value}")
            } else {
                value
                    .replace("%@", "Sample")
                    .replace("%[tt]@", "Sample")
                    .replace("%1$@", "Sample")
            };
            assert_eq!(original(&title), Some("Sample"), "{title}");
        }
    }

    #[test]
    fn system_patterns_match_localized_copy_names() {
        for title in [
            "Live copy 2",
            "Liveのコピー",
            "Live_副本",
            "Live副本",
            "Live - copie",
            "Copia di “Live”",
            "สำเนาของLive",
            "Live-kopi",
        ] {
            assert_eq!(original(title), Some("Live"), "{title}");
        }
        assert_eq!(original("Copia de Song 2"), Some("Song 2"));
        assert_eq!(original("Live copy edit"), None);
        assert_eq!(original(" copy"), None);
        assert!(localized_values(b"invalid").is_empty());
    }
}
