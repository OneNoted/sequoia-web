use pulldown_cmark::{Event, Options, Parser, html};

/// Render a Markdown string to sanitized HTML.
pub fn render_markdown(input: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;

    // Treat raw HTML in markdown as plain text to prevent stored XSS.
    let parser = Parser::new_ext(input, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(raw),
        other => other,
    });
    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);
    html_output
}

#[cfg(test)]
mod tests {
    use super::render_markdown;

    #[test]
    fn escapes_raw_html() {
        let html = render_markdown("hello <script>alert(1)</script> <img src=x onerror=1>");
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }

    #[test]
    fn keeps_markdown_formatting_features() {
        let html = render_markdown("**bold** ~~strike~~");
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<del>strike</del>"));
    }

    #[test]
    fn escapes_inline_html_tags() {
        let html = render_markdown("a <span>tag</span> b");
        assert!(!html.contains("<span>"));
        assert!(html.contains("&lt;span&gt;tag&lt;/span&gt;"));
    }
}
