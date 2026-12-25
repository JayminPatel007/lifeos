use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use chrono::NaiveDate;

use crate::date::Clock;

/// The LifeOS that a command talks to. Only one at a given address can have
/// a day of its own, so real data never gets a made-up today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Prod,
    Dev,
    At {
        addr: SocketAddr,
        today: Option<NaiveDate>,
    },
}

impl Target {
    pub fn addr(self) -> SocketAddr {
        match self {
            Target::Prod => (Ipv4Addr::LOCALHOST, 50151).into(),
            Target::Dev => (Ipv4Addr::LOCALHOST, 50051).into(),
            Target::At { addr, .. } => addr,
        }
    }

    /// The name of a file that belongs to this LifeOS and no other, without
    /// its ending, such as "127.0.0.1-50151".
    pub fn file_name(self) -> String {
        self.addr().to_string().replace(':', "-")
    }

    pub fn today(self, clock: &impl Clock) -> NaiveDate {
        match self {
            Target::At {
                today: Some(today), ..
            } => today,
            Target::Prod | Target::Dev | Target::At { today: None, .. } => clock.today(),
        }
    }

    /// What to do when nothing answers there.
    pub fn hint(self) -> &'static str {
        match self {
            Target::Prod => "The LifeOS icon in the menu bar shows its state, and can restart it.",
            Target::Dev => "Start the development server with scripts/dev.sh.",
            Target::At { .. } => "Check the address, and that a LifeOS server is running there.",
        }
    }
}

/// Where `lifeos` finds the files of every LifeOS. None without a home folder.
pub fn support_folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join("Library/Application Support/LifeOS"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock(NaiveDate);

    impl Clock for FixedClock {
        fn today(&self) -> NaiveDate {
            self.0
        }
    }

    #[test]
    fn today_is_the_clocks_unless_the_target_has_its_own() {
        let clock = FixedClock(NaiveDate::MIN);
        let own = NaiveDate::from_ymd_opt(2027, 1, 11).unwrap();
        let addr = Target::Dev.addr();

        assert_eq!(Target::Prod.today(&clock), NaiveDate::MIN);
        assert_eq!(
            Target::At { addr, today: None }.today(&clock),
            NaiveDate::MIN
        );
        assert_eq!(
            Target::At {
                addr,
                today: Some(own)
            }
            .today(&clock),
            own
        );
    }

    #[test]
    fn prod_and_dev_have_the_documented_addresses() {
        assert_eq!(Target::Prod.addr().to_string(), "127.0.0.1:50151");
        assert_eq!(Target::Dev.addr().to_string(), "127.0.0.1:50051");
        assert_eq!(Target::Prod.file_name(), "127.0.0.1-50151");
    }
}
