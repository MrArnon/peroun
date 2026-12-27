//! The front matter of a Markdown item.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontMatter {
    pub fields: Vec<(String, String)>,
    /// The byte offset where the body starts.
    pub body_start: usize,
}

pub fn front_matter(_text: &str) -> Result<Option<FrontMatter>, String> {
    Ok(None)
}
