use serde::{Deserialize, Serialize};
use teams_core::ActivityItem;
use url::Url;

use super::Kind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppLinkRule {
    pub app: String,
    pub origin: String,
    // Several Teams apps can share the same origin and display name.
    entity_app: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityLink {
    pub url: Url,
    pub app: Option<String>,
    pub rule: Option<AppLinkRule>,
}

impl ActivityLink {
    pub fn is_web(&self) -> bool {
        matches!(self.url.scheme(), "https" | "http")
    }

    pub fn destination(&self) -> String {
        if self.is_web() {
            self.url.origin().ascii_serialization()
        } else {
            self.url.to_string()
        }
    }

    pub(super) fn from_item(item: &ActivityItem, kind: Kind) -> Option<Self> {
        let url = app_base::open_link::openable_url(item.tap_url.as_deref()?)?;
        let url = Url::parse(&url).ok()?;
        let app = item
            .source_app_name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
        let rule = app
            .as_ref()
            .filter(|_| {
                kind == Kind::App
                    && url.scheme() == "https"
                    && url.username().is_empty()
                    && url.password().is_none()
            })
            .map(|name| AppLinkRule {
                app: name.clone(),
                origin: url.origin().ascii_serialization(),
                entity_app: url
                    .path()
                    .strip_prefix("/l/entity/")
                    .and_then(|rest| rest.split('/').next())
                    .map(str::to_owned),
            });
        Some(Self { url, app, rule })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(app: &str, url: &str) -> Option<ActivityLink> {
        ActivityLink::from_item(
            &ActivityItem {
                source_app_name: Some(app.into()),
                tap_url: Some(url.into()),
                ..Default::default()
            },
            Kind::App,
        )
    }

    #[test]
    fn remembering_an_app_does_not_approve_other_apps_or_sites() {
        let rule = |app, url| link(app, url).unwrap().rule.unwrap();
        let original = rule(
            "Updates",
            "https://teams.microsoft.com/l/entity/a/one?item=1",
        );
        assert_eq!(
            original,
            rule(
                "Updates",
                "https://teams.microsoft.com/l/entity/a/two?item=2"
            )
        );
        assert_ne!(
            original,
            rule("Updates", "https://teams.microsoft.com/l/entity/b/one")
        );
        assert_ne!(
            original,
            rule("Approvals", "https://teams.microsoft.com/l/entity/a/one")
        );
        assert_ne!(
            original,
            rule("Updates", "https://example.org/l/entity/a/one")
        );
    }

    #[test]
    fn unsupported_links_are_rejected_and_ambiguous_sources_always_prompt() {
        assert!(link("Updates", "file:///tmp/example").is_none());
        assert!(link(" ", "https://example.org").unwrap().rule.is_none());
        for url in [
            "http://example.org",
            "https://name@example.org",
            "msteams:/l/chat/0/0",
        ] {
            assert!(link("Updates", url).unwrap().rule.is_none());
        }
    }
}
