//! The `.build` file name: the build name with what Windows refuses replaced.

/// File extension of the in-game Build Planner files.
pub const EXTENSION: &str = "build";

/// Longest file stem kept, in characters (Windows paths stay well under `MAX_PATH` inside
/// `Documents\My Games\Path of Exile 2\BuildPlanner`).
const MAX_STEM: usize = 100;

/// Names Windows reserves for devices, with or without an extension.
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The build name as a file stem: `\ / : * ? " < > |` and control characters become `-`
/// (as PoB's `safeFilename`), dots and spaces at the ends are trimmed (Windows drops them),
/// a reserved device name gets a `_` prefix, the length is capped at 100 characters, and
/// an empty result is "Unnamed" (PoB's default).
pub fn safe_file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trim = |s: &str| {
        s.trim_matches(|c: char| c == '.' || c.is_whitespace())
            .to_string()
    };
    let capped: String = trim(&cleaned).chars().take(MAX_STEM).collect();
    let stem = trim(&capped);
    if stem.is_empty() {
        return "Unnamed".into();
    }
    let device = stem.split('.').next().unwrap_or_default().trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(device)) {
        return format!("_{stem}");
    }
    stem
}

/// `<safe stem>.build`.
pub fn file_name(build_name: &str) -> String {
    format!("{}.{EXTENSION}", safe_file_stem(build_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_what_windows_refuses() {
        assert_eq!(safe_file_stem("Witch: Fire/Ice?"), "Witch- Fire-Ice-");
        assert_eq!(safe_file_stem(r#"a\b*c"d<e>f|g"#), "a-b-c-d-e-f-g");
        assert_eq!(safe_file_stem("a\tb\nc"), "a-b-c");
    }

    #[test]
    fn trims_dots_and_spaces_and_defaults() {
        assert_eq!(safe_file_stem("  My build.  "), "My build");
        assert_eq!(safe_file_stem("  ..  "), "Unnamed");
        assert_eq!(safe_file_stem(""), "Unnamed");
    }

    #[test]
    fn caps_the_length_without_a_trailing_dot() {
        assert_eq!(safe_file_stem(&"x".repeat(300)).chars().count(), 100);
        let name = format!("{}. tail", "y".repeat(99));
        assert_eq!(safe_file_stem(&name), "y".repeat(99));
        // Characters, not bytes.
        assert_eq!(safe_file_stem(&"é".repeat(150)).chars().count(), 100);
    }

    #[test]
    fn reserved_device_names() {
        assert_eq!(safe_file_stem("CON"), "_CON");
        assert_eq!(safe_file_stem("lpt1.txt"), "_lpt1.txt");
        assert_eq!(safe_file_stem("Console"), "Console");
    }

    #[test]
    fn file_name_has_the_extension() {
        assert_eq!(
            file_name("Witchhunter Fireball"),
            "Witchhunter Fireball.build"
        );
        assert_eq!(file_name("../../evil"), "-..-evil.build");
    }
}
