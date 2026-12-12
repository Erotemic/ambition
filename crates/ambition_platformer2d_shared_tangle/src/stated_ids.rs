//! Which ids each content provider stated into a shared manifest.

/// The ids each content provider stated into a manifest several providers
/// extend, so a provider's next statement replaces exactly its own entries and
/// the provider keeps no list of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatedIds(std::collections::BTreeMap<String, Vec<String>>);

impl StatedIds {
    /// Record `ids` as `provider`'s, and return what it stated before.
    pub fn replace(&mut self, provider: &str, ids: Vec<String>) -> Vec<String> {
        self.0.insert(provider.to_string(), ids).unwrap_or_default()
    }

    /// Whether `provider` has stated entries here.
    pub fn states(&self, provider: &str) -> bool {
        self.0.contains_key(provider)
    }
}
