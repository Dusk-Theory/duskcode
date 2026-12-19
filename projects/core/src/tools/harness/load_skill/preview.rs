//! Preview a public skill as untrusted text. Never install or execute its contents.
use crate::{plugins::store, tools::tool::ToolContext};
use anyhow::{Result, bail, ensure};
use reqwest::Url;

fn resolve(source: &str) -> Result<Url> {
    let mut url = Url::parse(source)?;
    ensure!(
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none(),
        "Provide a public HTTPS link without credentials or query parameters"
    );
    url.set_fragment(None);
    if url.host_str() != Some("github.com") {
        return Ok(url);
    }
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    let raw = match parts.as_slice() {
        [owner, repo] => format!("{owner}/{repo}/HEAD/SKILL.md"),
        [owner, repo, "blob", rev, path @ ..] if !path.is_empty() => {
            format!("{owner}/{repo}/{rev}/{}", path.join("/"))
        }
        [owner, repo, "tree", rev, path @ ..] => format!(
            "{owner}/{repo}/{rev}/{}SKILL.md",
            if path.is_empty() {
                String::new()
            } else {
                format!("{}/", path.join("/"))
            }
        ),
        _ => bail!("Expected a GitHub repository, skill folder or SKILL.md link"),
    };
    Ok(Url::parse(&format!(
        "https://raw.githubusercontent.com/{raw}"
    ))?)
}

pub(super) async fn preview(context: &ToolContext, source: &str) -> Result<String> {
    let url = resolve(source)?;
    context
        .ask_owner(crate::tools::approvals::Request::Settings {
            change: format!("Preview external skill text from {url}"),
        })
        .await?;
    let text = String::from_utf8(store::skill_text(url.as_str()).await?)?;
    ensure!(
        !text.trim().is_empty() && !text.contains('\0') && !text.trim_start().starts_with('<'),
        "Expected a Markdown skill document"
    );
    Ok(store::origin::wrap("skill preview", url.as_str(), &text))
}

#[cfg(test)]
mod tests {
    #[test]
    fn github_and_direct_links() {
        for path in ["tree/main/a%20b", "blob/main/a%20b/SKILL.md#usage"] {
            assert_eq!(
                super::resolve(&format!("https://github.com/x/y/{path}"))
                    .unwrap()
                    .as_str(),
                "https://raw.githubusercontent.com/x/y/main/a%20b/SKILL.md"
            );
        }
        assert_eq!(
            super::resolve("https://github.com/x/y").unwrap().path(),
            "/x/y/HEAD/SKILL.md"
        );
        assert_eq!(
            super::resolve("https://example.org/a.md")
                .unwrap()
                .host_str(),
            Some("example.org")
        );
        for bad in [
            "http://example.org",
            "file:///etc",
            "https://a:b@example.org",
            "https://example.org/?token=x",
        ] {
            assert!(super::resolve(bad).is_err())
        }
    }
}
