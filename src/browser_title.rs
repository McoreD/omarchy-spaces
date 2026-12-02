//! The title of the page a browser window shows, for naming a tab after it
//! (fork-only, see fork/README.md). Chromium and its relatives, by window
//! class; Spaces' browser adapters don't tell it.

/// What a window of `class` shows, from its title, without the ` - <brand>`
/// the browser adds: `None` when the class has no brand known, or the title
/// doesn't end in it. The class is compared in lower case, as Hyprland and
/// the adapters have it.
pub fn without_brand<'a>(class: &str, title: &'a str) -> Option<&'a str> {
    let brands: &[&str] = match class.to_lowercase().as_str() {
        "google-chrome" => &["Google Chrome"],
        "chromium" => &["Chromium"],
        "brave-browser" => &["Brave"],
        "brave-origin" => &["Brave Origin", "Brave"],
        "microsoft-edge" => &["Microsoft Edge", "Microsoft\u{200b} Edge"],
        _ => return None,
    };
    brands
        .iter()
        .find_map(|brand| title.strip_suffix(brand)?.strip_suffix(" - "))
}

/// The page a regular window shows, from its title: `<page> - Google Chrome`.
/// `None` for a new tab, and for a title that has more after the brand (a
/// profile's name, another window's tab count), which isn't told from a page's.
pub fn page_title(class: &str, title: &str) -> Option<String> {
    let page = without_brand(class, title)?;
    (!page.is_empty() && page != "New Tab").then(|| page.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_a_tab_after_the_page() {
        let of = |class, title| page_title(class, title);
        assert_eq!(
            of("google-chrome", "Docs - Google Chrome"),
            Some("Docs".into())
        );
        assert_eq!(
            of("google-chrome", "A - B - Google Chrome"),
            Some("A - B".into())
        );
        assert_eq!(of("chromium", "Docs - Chromium"), Some("Docs".into()));
        assert_eq!(of("brave-browser", "Docs - Brave"), Some("Docs".into()));
        assert_eq!(
            of("brave-origin", "Docs - Brave Origin"),
            Some("Docs".into())
        );
        assert_eq!(of("brave-origin", "Docs - Brave"), Some("Docs".into()));
        assert_eq!(of("brave-origin", "New Tab - Brave Origin"), None);
        assert_eq!(of("brave-origin", "Docs - Brave Origin - Work"), None);
        assert_eq!(
            of("microsoft-edge", "Docs - Microsoft Edge"),
            Some("Docs".into())
        );
        assert_eq!(
            of("microsoft-edge", "Docs - Microsoft\u{200b} Edge"),
            Some("Docs".into())
        );
        assert_eq!(of("microsoft-edge", "New Tab - Microsoft Edge"), None);
        assert_eq!(of("microsoft-edge", "Docs - Microsoft Edge - Work"), None);
        assert_eq!(of("google-chrome", "New Tab - Google Chrome"), None);
        assert_eq!(of("google-chrome", "Docs - Google Chrome - Work"), None);
        assert_eq!(of("google-chrome", "Google Chrome"), None);
        assert_eq!(of("chromium", "Docs - Google Chrome"), None);
        assert_eq!(of("kitty", "Docs - Google Chrome"), None);
    }
}
