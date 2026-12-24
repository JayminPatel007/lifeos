use uuid::Uuid;

macro_rules! id {
    ($name:ident) => {
        /// A UUIDv7 the client creates, so a retried create lands once.
        /// v7 ids sort in creation order.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            #[expect(
                clippy::new_without_default,
                reason = "a Default that returns a fresh random id would surprise callers"
            )]
            pub fn new() -> Self {
                Self(Uuid::now_v7())
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

id!(ActionId);
id!(LifeAspirationId);
id!(GoalId);
id!(ProjectId);
id!(RoutineId);
id!(DuoCycleId);
id!(TopicId);
id!(NeuroBitId);
id!(PersonId);
id!(InteractionId);
id!(NotableId);
id!(TrackerId);

/// The kinds of thing that a start of an id can be of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdKind {
    Action,
    LifeAspiration,
    Goal,
    Project,
    Routine,
    Topic,
    NeuroBit,
    Person,
    Interaction,
    Notable,
    Tracker,
}

/// The start of an id, for someone who types it, such as `0198b1c2` or
/// `0198b1c2-7d`. It does not say how many things have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdStart {
    lowest: Uuid,
    digits: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "the start of an id has at least {} characters, each 0 to 9 or a to f",
    IdStart::MIN_DIGITS
)]
pub struct NoIdStart;

impl IdStart {
    /// As in git. Fewer fit too much.
    pub const MIN_DIGITS: usize = 4;
    const ID_DIGITS: usize = 32;
    /// Where a written id has its dashes.
    const DASHES: [usize; 4] = [8, 13, 18, 23];

    pub fn parse(raw: &str) -> Result<Self, NoIdStart> {
        let (mut lowest, mut digits) = (0u128, 0);
        for (place, letter) in raw.chars().enumerate() {
            if letter == '-' && Self::DASHES.contains(&place) {
                continue;
            }
            let digit = letter.to_digit(16).ok_or(NoIdStart)?;
            digits += 1;
            if digits > Self::ID_DIGITS {
                return Err(NoIdStart);
            }
            lowest |= u128::from(digit) << (4 * (Self::ID_DIGITS - digits));
        }
        if digits < Self::MIN_DIGITS {
            return Err(NoIdStart);
        }
        Ok(IdStart {
            lowest: Uuid::from_u128(lowest),
            digits,
        })
    }

    /// The ids that start so are the ones from here to `highest`.
    pub fn lowest(&self) -> Uuid {
        self.lowest
    }

    pub fn highest(&self) -> Uuid {
        let rest = u128::MAX.checked_shr(4 * self.digits as u32);
        Uuid::from_u128(self.lowest.as_u128() | rest.unwrap_or(0))
    }
}

/// As the start of a written id, with its dashes.
impl std::fmt::Display for IdStart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dashes = Self::DASHES.iter().zip(0..);
        let dashes = dashes.filter(|(place, before)| self.digits + before > **place);
        let length = self.digits + dashes.count();
        f.write_str(&self.lowest.to_string()[..length])
    }
}
