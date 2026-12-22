//! A small snapshot of the workspace. Only fixed labels reach the prompt,
//! never executable strings or other text copied from project files.
use crate::init::files::read_regular;
use std::path::Path;

pub(super) fn append(root: &Path, text: &mut String) {
    let file = |name: &str| {
        root.join(name)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
    };
    let mut manifests = Vec::new();
    let mut checks = Vec::new();
    for (name, check) in [
        ("Cargo.toml", "cargo test"),
        ("go.mod", "go test ./..."),
        ("pytest.ini", "pytest"),
        ("pyproject.toml", ""),
        ("uv.lock", ""),
        ("Makefile", ""),
        ("CMakeLists.txt", ""),
        ("pom.xml", "mvn test"),
    ] {
        if file(name) {
            manifests.push(name);
            if !check.is_empty() {
                checks.push(check.to_owned());
            }
        }
    }
    if file("package.json") {
        manifests.push("package.json");
        let manager = [
            ("pnpm-lock.yaml", "pnpm"),
            ("yarn.lock", "yarn"),
            ("bun.lock", "bun"),
            ("bun.lockb", "bun"),
            ("package-lock.json", "npm"),
        ]
        .into_iter()
        .find(|(lock, _)| file(lock));
        if let Some((lock, pm)) = manager {
            manifests.push(lock);
            if let Ok(bytes) = read_regular(&root.join("package.json"), 128 * 1024)
                && let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes)
            {
                for task in ["test", "lint", "typecheck", "build"] {
                    if json["scripts"][task].is_string() {
                        checks.push(format!("{pm} run {task}"));
                    }
                }
            }
        }
    }
    if manifests.is_empty() {
        return;
    }
    text.push_str(&format!("Startup snapshot: {}.\n", manifests.join(", ")));
    if !checks.is_empty() {
        text.push_str(&format!(
            "Possible checks (verify first): {}.\n",
            checks.join(", ")
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_constants_from_detected_manifests() {
        let dir = crate::testing::temp_dir("project_facts");
        std::fs::create_dir_all(&dir).unwrap();
        let mut text = String::new();
        append(&dir, &mut text);
        assert!(text.is_empty());
        for f in ["Cargo.toml", "pnpm-lock.yaml"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        std::fs::write(
            dir.join("package.json"),
            r#"{"scripts":{"test":"secret","custom":"hidden"}}"#,
        )
        .unwrap();
        append(&dir, &mut text);
        assert!(text.contains("cargo test") && text.contains("pnpm run test"));
        assert!(!text.contains("secret") && !text.contains("hidden") && !text.contains("lint"));
    }
}
