//! The entries of a manifest several content providers extend, each kept with
//! the contribution that made it.

/// One contribution to a [`ProvidedEntries`]: entries registered with no
/// provider, or a provider's statement.
#[derive(Clone, Debug, PartialEq)]
enum Contribution<E> {
    Registered(Vec<E>),
    Stated { provider: String, entries: Vec<E> },
}

/// The entries of a manifest several providers extend, in contribution order.
///
/// A provider's statement occupies one place in that order. Its next statement
/// (a content reload) replaces exactly that statement's entries in the same
/// place, so it withdraws only ids the provider stated itself and keeps its
/// precedence against every other contribution. An entry registered with no
/// provider is never withdrawn. The manifest that owns this decides what one
/// id means when two entries share it (each of ours lets the later one win).
#[derive(Clone, Debug, PartialEq)]
pub struct ProvidedEntries<E>(Vec<Contribution<E>>);

impl<E> Default for ProvidedEntries<E> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<E> ProvidedEntries<E> {
    /// Append entries no provider owns.
    pub fn register(&mut self, entries: impl IntoIterator<Item = E>) {
        self.0.push(Contribution::Registered(entries.into_iter().collect()));
    }

    /// State `provider`'s entries. A first statement goes last; a later one
    /// replaces the earlier one in its place.
    pub fn state(&mut self, provider: &str, entries: impl IntoIterator<Item = E>) {
        let entries: Vec<E> = entries.into_iter().collect();
        for contribution in &mut self.0 {
            if let Contribution::Stated { provider: owner, entries: stated } = contribution {
                if owner == provider {
                    *stated = entries;
                    return;
                }
            }
        }
        self.0.push(Contribution::Stated { provider: provider.to_string(), entries });
    }

    /// Whether `provider` has stated entries here, even none.
    pub fn states(&self, provider: &str) -> bool {
        self.0.iter().any(|contribution| matches!(contribution, Contribution::Stated { provider: owner, .. } if owner == provider))
    }

    /// Every entry, in contribution order.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &E> {
        self.0.iter().flat_map(|contribution| match contribution {
            Contribution::Registered(entries) | Contribution::Stated { entries, .. } => entries.iter(),
        })
    }
}

