//! The progress of a game ([`Status`]) and the attributes of its ending ([`AttrValue`]).

use std::fmt;

/// The progress of a game, returned by `RuleSet::status` (declare it with `#[rule(status)]`).
///
/// Waiting for input and being finished carry attributes. Both are `non_exhaustive` so that more can be added later:
/// build them with [`Status::awaiting`] / [`Status::awaiting_from`] / [`Status::finished`], and match them with `..`,
/// as in `Status::Finished { result, .. }`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Status {
    /// In progress. It is not waiting for input, and `step` may advance
    Running,
    /// Waiting for someone's input (a command). `step` does not change anything (for example, a person's turn)
    #[non_exhaustive]
    AwaitingInput {
        /// The names of the roles it waits for (such as `p2` and `p3`, written as in scripts and logs). Empty means
        /// unspecified. When several are awaited at once (discarding on a 7, answering a trade), list them all. The
        /// order has no meaning
        from: Vec<String>,
    },
    /// The game is over
    #[non_exhaustive]
    Finished {
        /// The label for the kind of result, such as `p1_win`, `draw`, `clear` or `timeout`. Tallies such as win rates
        /// count this string, so treat it as a **stable identifier** and do not rename it. Put numbers and ranks in
        /// `attributes` / `ranking` instead of packing them into the label
        result: String,
        /// Attributes of the ending (names and values, in the order added), such as `turns=97`, `vp_p1=10`, `stars=2`
        /// or `by=goblin`. Names are stable identifiers too. Tallies use numbers for means and distributions, and
        /// text for counts per kind
        attributes: Vec<(String, AttrValue)>,
        /// The ranking, best first, with ties in the same group: `[[p1], [p4], [p2, p3]]`. Empty for games without one
        ranking: Vec<Vec<String>>,
    },
}

impl Status {
    /// Waiting for input, without saying from whom.
    pub fn awaiting() -> Self {
        Status::AwaitingInput { from: Vec::new() }
    }

    /// Waiting for input from the named roles.
    pub fn awaiting_from<I, S>(from: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Status::AwaitingInput {
            from: from.into_iter().map(Into::into).collect(),
        }
    }

    /// Makes a finished status. Add attributes and a ranking with [`Status::attr`] / [`Status::ranked`].
    pub fn finished(result: impl Into<String>) -> Self {
        Status::Finished {
            result: result.into(),
            attributes: Vec::new(),
            ranking: Vec::new(),
        }
    }

    /// Adds one attribute to the ending (an integer or a string). Does nothing if the status is not finished.
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<AttrValue>) -> Self {
        if let Status::Finished { attributes, .. } = &mut self {
            attributes.push((name.into(), value.into()));
        }
        self
    }

    /// Sets the ranking, best first, with ties in the same group. Does nothing if the status is not finished.
    pub fn ranked<I, G, S>(mut self, ranks: I) -> Self
    where
        I: IntoIterator<Item = G>,
        G: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if let Status::Finished { ranking, .. } = &mut self {
            *ranking = ranks
                .into_iter()
                .map(|g| g.into_iter().map(Into::into).collect())
                .collect();
        }
        self
    }

    /// Whether the game is over.
    pub fn is_finished(&self) -> bool {
        matches!(self, Status::Finished { .. })
    }

    /// Whether it is waiting for input.
    pub fn is_awaiting(&self) -> bool {
        matches!(self, Status::AwaitingInput { .. })
    }

    /// The names of the roles it waits for (empty if it is not waiting).
    pub fn awaiting_roles(&self) -> &[String] {
        match self {
            Status::AwaitingInput { from } => from,
            _ => &[],
        }
    }

    /// The result label (`None` if the game is not over).
    pub fn result(&self) -> Option<&str> {
        match self {
            Status::Finished { result, .. } => Some(result),
            _ => None,
        }
    }

    /// The attributes of the ending (empty if the game is not over).
    pub fn attributes(&self) -> &[(String, AttrValue)] {
        match self {
            Status::Finished { attributes, .. } => attributes,
            _ => &[],
        }
    }

    /// Looks up an attribute of the ending by name.
    pub fn attribute(&self, name: &str) -> Option<&AttrValue> {
        self.attributes()
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }

    /// The ranking (empty if the game is not over).
    pub fn ranking(&self) -> &[Vec<String>] {
        match self {
            Status::Finished { ranking, .. } => ranking,
            _ => &[],
        }
    }
}

/// The value of an ending's attribute: an integer or a string. Make one with `From<i64>` and the like.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AttrValue {
    /// An integer (a score, a number of turns, lives left and so on)
    Int(i64),
    /// A string (the kind of enemy defeated, the reason for the ending and so on). Keep it a stable identifier
    Text(String),
}

impl AttrValue {
    /// The value, if it is an integer.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            AttrValue::Int(v) => Some(*v),
            AttrValue::Text(_) => None,
        }
    }

    /// The value, if it is a string.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            AttrValue::Int(_) => None,
            AttrValue::Text(t) => Some(t),
        }
    }
}

impl fmt::Display for AttrValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AttrValue::Int(v) => write!(f, "{v}"),
            AttrValue::Text(t) => f.write_str(t),
        }
    }
}

macro_rules! attr_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for AttrValue {
            fn from(v: $t) -> Self {
                AttrValue::Int(i64::from(v))
            }
        }
    )*};
}
attr_from_int!(i8, i16, i32, i64, u8, u16, u32);

impl From<usize> for AttrValue {
    /// Values that do not fit in `i64` saturate (not a concern at the sizes attributes have)
    fn from(v: usize) -> Self {
        AttrValue::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<u64> for AttrValue {
    fn from(v: u64) -> Self {
        AttrValue::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<&str> for AttrValue {
    fn from(v: &str) -> Self {
        AttrValue::Text(v.to_string())
    }
}

impl From<String> for AttrValue {
    fn from(v: String) -> Self {
        AttrValue::Text(v)
    }
}
