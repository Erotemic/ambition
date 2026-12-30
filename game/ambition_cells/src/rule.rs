//! What a cell becomes.

/// A rule of a cellular automaton.
///
/// State 0 is a dead (empty) cell. The two-dimensional rules count the eight
/// cells around a cell (the Moore neighbourhood).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Two states. A dead cell with a number of live neighbours in `birth`
    /// becomes live; a live cell with a number in `survive` stays live. Each
    /// is a set of bits, bit `n` for `n` neighbours. Conway's Life is
    /// `B3/S23`.
    LifeLike { birth: u16, survive: u16 },
    /// Life-like, but a live cell that does not survive goes through the
    /// dying states `2..states` before it is dead. Only live cells (state 1)
    /// count as neighbours, and a dying cell cannot be born again until it is
    /// dead. Brian's Brain is `B2/S/C3`.
    Generations { birth: u16, survive: u16, states: u8 },
    /// One dimension, two states, three neighbours (Wolfram's numbering): bit
    /// `4l + 2c + r` of `rule` is the next state of a cell `c` between `l`
    /// and `r`. A field of this rule keeps each generation as a row.
    Elementary { rule: u8 },
    /// `states` states in a cycle. A cell in state `k` goes to `k + 1` (and
    /// the last to 0) when at least `threshold` of its neighbours are in
    /// `k + 1` already. From a random soup, it makes spirals.
    Cyclic { states: u8, threshold: u8 },
}

/// Names an author can write for well-known rules.
const NAMED: &[(&str, &str)] = &[
    ("life", "B3/S23"),
    ("conway", "B3/S23"),
    ("highlife", "B36/S23"),
    ("seeds", "B2/S"),
    ("day_and_night", "B3678/S34678"),
    ("replicator", "B1357/S1357"),
    ("maze", "B3/S12345"),
    ("brians_brain", "B2/S/C3"),
    ("star_wars", "B2/S345/C4"),
];

impl Rule {
    /// Conway's Game of Life, `B3/S23`.
    pub const LIFE: Rule = Rule::LifeLike { birth: 1 << 3, survive: (1 << 2) | (1 << 3) };

    /// Read a rule. It is a name (`life`, `highlife`, `seeds`,
    /// `day_and_night`, `replicator`, `maze`, `brians_brain`, `star_wars`) or
    /// a notation:
    ///
    /// - `B3/S23`: Life-like. The digits after `B` are the neighbour counts
    ///   that make a cell; after `S`, the counts that keep one.
    /// - `B2/S/C3`: Generations, with the number of states after `C`.
    /// - `W90` (or `rule 90`): an elementary rule.
    /// - `C14/T1`: cyclic, with its states and its threshold (1 when it
    ///   is not written).
    pub fn parse(text: &str) -> Result<Rule, String> {
        let trimmed = text.trim();
        let lower = trimmed.to_ascii_lowercase();
        if let Some((_, notation)) = NAMED.iter().find(|(name, _)| *name == lower) {
            return Rule::parse(notation);
        }
        let elementary = lower.strip_prefix("rule").map(str::trim).or_else(|| lower.strip_prefix('w'));
        if let Some(number) = elementary.filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())) {
            return number
                .parse::<u8>()
                .map(|rule| Rule::Elementary { rule })
                .map_err(|_| format!("`{trimmed}`: an elementary rule is a number from 0 to 255"));
        }
        let (mut birth, mut survive, mut states, mut threshold) = (None, None, None, None);
        for token in lower.split('/') {
            let token = token.trim();
            let Some(tag) = token.chars().next() else {
                return Err(format!("`{trimmed}` has an empty part between two `/`"));
            };
            let body = &token[tag.len_utf8()..];
            match tag {
                'b' | 's' => {
                    let mut set = 0u16;
                    for digit in body.chars() {
                        let n = digit.to_digit(10).filter(|n| *n <= 8).ok_or_else(|| {
                            format!("`{trimmed}`: `{digit}` after `{}` is not a number of neighbours (0 to 8)", tag.to_ascii_uppercase())
                        })?;
                        set |= 1 << n;
                    }
                    let slot = if tag == 'b' { &mut birth } else { &mut survive };
                    if slot.replace(set).is_some() {
                        return Err(format!("`{trimmed}` says `{}` two times", tag.to_ascii_uppercase()));
                    }
                }
                'c' | 't' => {
                    let n = body
                        .parse::<u8>()
                        .map_err(|_| format!("`{trimmed}`: `{token}` needs a number after `{}`", tag.to_ascii_uppercase()))?;
                    let slot = if tag == 'c' { &mut states } else { &mut threshold };
                    if slot.replace(n).is_some() {
                        return Err(format!("`{trimmed}` says `{}` two times", tag.to_ascii_uppercase()));
                    }
                }
                _ => {
                    return Err(format!(
                        "`{trimmed}` is not a rule: write a name (life, highlife, seeds, brians_brain, ...), \
                         B3/S23, B2/S/C3, W90 or C14/T1"
                    ))
                }
            }
        }
        match (birth, survive, states, threshold) {
            (Some(birth), Some(survive), None | Some(2), None) => Ok(Rule::LifeLike { birth, survive }),
            (Some(birth), Some(survive), Some(states), None) if states > 2 => Ok(Rule::Generations { birth, survive, states }),
            (None, None, Some(states), threshold) if states >= 2 => {
                let threshold = threshold.unwrap_or(1);
                if (1..=8).contains(&threshold) {
                    Ok(Rule::Cyclic { states, threshold })
                } else {
                    Err(format!("`{trimmed}`: a cyclic threshold is from 1 to 8 neighbours"))
                }
            }
            (Some(_), None, ..) | (None, Some(_), ..) => Err(format!("`{trimmed}` needs both a `B` part and an `S` part")),
            (Some(_), Some(_), _, Some(_)) => Err(format!("`{trimmed}`: `T` is a threshold of a cyclic rule, which has no `B` or `S`")),
            _ => Err(format!("`{trimmed}` needs at least two states")),
        }
    }

    /// How many states a cell of this rule can be in, the dead state with them.
    pub fn states(&self) -> u8 {
        match *self {
            Rule::LifeLike { .. } | Rule::Elementary { .. } => 2,
            Rule::Generations { states, .. } | Rule::Cyclic { states, .. } => states,
        }
    }

    /// True for a rule whose cells are a row ([`Rule::Elementary`]).
    pub fn is_one_dimensional(&self) -> bool {
        matches!(self, Rule::Elementary { .. })
    }

    /// The rule in the notation [`Rule::parse`] reads.
    pub fn notation(&self) -> String {
        let digits = |set: u16| (0..=8).filter(|n| set & (1 << n) != 0).map(|n| char::from(b'0' + n as u8)).collect::<String>();
        match *self {
            Rule::LifeLike { birth, survive } => format!("B{}/S{}", digits(birth), digits(survive)),
            Rule::Generations { birth, survive, states } => format!("B{}/S{}/C{states}", digits(birth), digits(survive)),
            Rule::Elementary { rule } => format!("W{rule}"),
            Rule::Cyclic { states, threshold } => format!("C{states}/T{threshold}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_reads_from_its_name_and_its_notation_and_writes_back() {
        assert_eq!(Rule::parse("life"), Ok(Rule::LIFE));
        assert_eq!(Rule::parse(" b3/s23 "), Ok(Rule::LIFE));
        assert_eq!(Rule::parse("brians_brain"), Ok(Rule::Generations { birth: 1 << 2, survive: 0, states: 3 }));
        assert_eq!(Rule::parse("rule 90"), Ok(Rule::Elementary { rule: 90 }));
        assert_eq!(Rule::parse("C14/T1"), Ok(Rule::Cyclic { states: 14, threshold: 1 }));
        assert_eq!(Rule::parse("C5"), Ok(Rule::Cyclic { states: 5, threshold: 1 }));
        for notation in ["B3/S23", "B36/S23", "B2/S", "B2/S345/C4", "W150", "C14/T2"] {
            assert_eq!(Rule::parse(notation).unwrap().notation(), notation);
        }
    }

    #[test]
    fn a_rule_that_cannot_be_read_says_why() {
        for (text, says) in [
            ("B9/S23", "0 to 8"),
            ("B3", "both a `B` part and an `S` part"),
            ("W256", "0 to 255"),
            ("B3/S23/T2", "threshold of a cyclic rule"),
            ("C8/T9", "1 to 8"),
            ("lif", "is not a rule"),
            ("é3/s23", "is not a rule"),
        ] {
            let error = Rule::parse(text).unwrap_err();
            assert!(error.contains(says), "{text}: {error}");
        }
    }
}
