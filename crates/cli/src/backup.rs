//! `lifeos backup`. The program behind the menu bar icon of an installed
//! LifeOS answers these calls, because the server is stopped during a restore.
//! It listens on a socket file, so they work while the server is down.

use std::fs::File;
use std::future::Future;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::time::Duration;

use chrono::DateTime;
use clap::{Args, Subcommand};
use domain::IdStart;
use proto::lifeos::v1 as pb;
use proto::lifeos::v1::backup_service_client::BackupServiceClient;
use proto::lifeos::v1::restore_backup_request::Source;
use serde::Serialize;
use tokio::time::timeout;
use tonic::transport::{Channel, Endpoint};
use tonic::{Response, Status};

use crate::error::{Error, Refusal};
use crate::target::{self, Target};
use crate::text::OneLine;
use crate::view::{Answer, Titled, View};

const LIST_TIMEOUT: Duration = Duration::from_secs(2);
const CREATE_TIMEOUT: Duration = Duration::from_secs(60);
/// The question on the screen alone may take 5 of these minutes.
const RESTORE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// A refusal comes sooner, and then there is no question to look for.
const ASKED_AFTER: Duration = Duration::from_millis(300);
/// As many as the server names for another start of an id.
const MATCHES_SHOWN: usize = 10;

#[derive(Debug, PartialEq, Eq, Subcommand)]
pub enum BackupCommand {
    /// List every backup, the newest first
    List,
    /// Back up everything in LifeOS now
    ///
    /// You can keep working meanwhile. LifeOS also makes a backup each day by
    /// itself.
    Create,
    /// Go back to a backup, after you say yes on the screen
    ///
    /// LifeOS always asks on the screen of this Mac first, and no flag skips
    /// that. What you entered since the backup leaves LifeOS. A backup of how
    /// it is now is made before, so you can come back to it. The app closes
    /// meanwhile, and saves what you typed.
    ///
    /// The command waits for your answer, for up to 5 minutes, and for the
    /// restore.
    Restore(Chosen),
}

/// The backup to go back to.
#[derive(Debug, PartialEq, Eq, Args)]
#[group(required = true, multiple = false)]
pub struct Chosen {
    /// An id from `lifeos backup list`, or the start of one, such as 20261226-0912
    #[arg(value_parser = parse_start)]
    id: Option<String>,
    /// A backup in another place, such as one from another Mac
    #[arg(long, value_name = "PATH")]
    file: Option<PathBuf>,
}

fn parse_start(raw: &str) -> Result<String, String> {
    let start = raw.strip_suffix(".dump").unwrap_or(raw);
    let is_start = start.len() >= IdStart::MIN_DIGITS
        && (start.bytes()).all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'.');
    is_start.then(|| start.to_owned()).ok_or_else(|| {
        "use an id from `lifeos backup list`, or the start of one, such as 20261226-0912. For a \
         file, use --file"
            .to_owned()
    })
}

impl BackupCommand {
    /// `is_quiet` keeps all but the answer away from the user's terminal.
    pub async fn run(self, target: Target, is_quiet: bool) -> Result<Answer, Error> {
        match self {
            BackupCommand::List => {
                let backups = Keeper::of(target)?.list().await?;
                Ok(BackupsView {
                    backups: (backups.into_iter())
                        .map(BackupView::new)
                        .collect::<Result<_, _>>()?,
                }
                .into())
            }
            BackupCommand::Create => {
                let backup = BackupView::made(Keeper::of(target)?.create().await?)?;
                Ok(CreatedView { backup }.into())
            }
            BackupCommand::Restore(chosen) => chosen.restore(target, is_quiet).await,
        }
    }
}

impl Chosen {
    async fn restore(self, target: Target, is_quiet: bool) -> Result<Answer, Error> {
        let file = self.file.map(|file| readable(&file)).transpose()?;
        let keeper = Keeper::of(target)?;
        // Also for a file: from here on, no answer means that nobody knows how it ended.
        let backups = keeper.list().await?;
        let backup = self.id.map(|start| find(backups, &start)).transpose()?;
        let source = match (&backup, &file) {
            (Some(backup), _) => Source::Id(backup.id.clone()),
            (None, Some(file)) => Source::Path(file.clone()),
            (None, None) => unreachable!("clap asks for one of the two"),
        };
        let mut restore = pin!(keeper.restore(source));
        let reply = match timeout(ASKED_AFTER, &mut restore).await {
            Ok(reply) => reply?,
            Err(_) => {
                if !is_quiet {
                    let _ = writeln!(io::stderr(), "Answer the question on your screen.");
                }
                restore.await?
            }
        };
        if reply.cancelled {
            return Err(Error::Refused {
                refusal: Refusal::Cancelled,
                message: "the restore was cancelled on the screen, or nobody answered there. \
                          Nothing changed"
                    .to_owned(),
            });
        }
        Ok(RestoredView {
            backup: backup.map(BackupView::new).transpose()?,
            file,
            before_restore: BackupView::made(reply.before_restore)?,
        }
        .into())
    }
}

/// The whole path of a file that can be read, before anyone is asked about it.
fn readable(file: &Path) -> Result<String, Error> {
    let name = file.display();
    let cannot_read = |e: io::Error| Error::usage(format!("cannot read {name}: {e}"));
    let path = file.canonicalize().map_err(cannot_read)?;
    let opened = File::open(&path).and_then(|file| file.metadata());
    if !opened.map_err(cannot_read)?.is_file() {
        return Err(Error::usage(format!("{name} is not a file")));
    }
    path.into_os_string()
        .into_string()
        .map_err(|_| Error::usage(format!("the path of {name} is not UTF-8")))
}

/// The one backup whose id is `start` or starts with it.
fn find(backups: Vec<pb::Backup>, start: &str) -> Result<pb::Backup, Error> {
    let mut found: Vec<_> = (backups.into_iter())
        .filter(|backup| backup.id.starts_with(start))
        .collect();
    if let Some(whole) = found.iter().position(|backup| backup.id == start) {
        return Ok(found.swap_remove(whole));
    }
    match found.len() {
        0 => Err(Error::no_id_starts_with("backup", start, "backup")),
        1 => Ok(found.remove(0)),
        count => Err(Error::Ambiguous {
            thing: "backup",
            start: start.to_owned(),
            matches: (found.into_iter())
                .take(MATCHES_SHOWN)
                .map(|backup| {
                    let view = BackupView::new(backup)?;
                    Ok(Titled {
                        title: format!("{}, {}", view.time, view.reason),
                        id: view.id,
                    })
                })
                .collect::<Result<_, Error>>()?,
            more: count > MATCHES_SHOWN,
        }),
    }
}

/// The program that keeps the backups of one LifeOS.
struct Keeper {
    target: Target,
    calls: BackupServiceClient<Channel>,
}

impl Keeper {
    fn of(target: Target) -> Result<Self, Error> {
        if target == Target::Dev {
            return Err(Error::Refused {
                refusal: Refusal::NotAllowed,
                message: "development has no backups. Only an installed LifeOS has them".to_owned(),
            });
        }
        // The program that listens makes the file, so there is none before it ran.
        let socket = target::support_folder()
            .map(|folder| folder.join(format!("sockets/{}.sock", target.file_name())))
            .filter(|socket| socket.exists())
            .ok_or_else(|| cannot_reach(target))?;
        let socket = socket.to_str().ok_or_else(|| cannot_reach(target))?;
        let channel = Endpoint::from_shared(format!("unix://{socket}"))
            .expect("every path is one of a socket")
            .connect_lazy();
        Ok(Keeper {
            target,
            calls: BackupServiceClient::new(channel),
        })
    }

    async fn list(&self) -> Result<Vec<pb::Backup>, Error> {
        let mut calls = self.calls.clone();
        let reply = calls.list_backups(pb::ListBackupsRequest {});
        Ok(self.call(LIST_TIMEOUT, reply).await?.backups)
    }

    async fn create(&self) -> Result<Option<pb::Backup>, Error> {
        // From here on, no answer means that nobody knows, and not that nobody is there.
        self.list().await?;
        let mut calls = self.calls.clone();
        let reply = calls.create_backup(pb::CreateBackupRequest {});
        match self.call(CREATE_TIMEOUT, reply).await {
            Err(Error::Unreachable(_)) => Err(Error::Unreachable(format!(
                "LifeOS at {} did not say whether it made the backup. If it did, `lifeos backup \
                 list` has it.",
                self.target.addr()
            ))),
            reply => Ok(reply?.backup),
        }
    }

    async fn restore(&self, source: Source) -> Result<pb::RestoreBackupResponse, Error> {
        let mut calls = self.calls.clone();
        let reply = calls.restore_backup(pb::RestoreBackupRequest {
            source: Some(source),
        });
        match self.call(RESTORE_TIMEOUT, reply).await {
            Err(Error::Unreachable(_)) => Err(Error::Unreachable(format!(
                "LifeOS at {} did not say how the restore ended. Either it is still at it, or the \
                 program behind its menu bar icon stopped. Your data is all as it was, or all as \
                 in the backup. Open LifeOS to see which.",
                self.target.addr()
            ))),
            reply => reply,
        }
    }

    async fn call<T>(
        &self,
        limit: Duration,
        reply: impl Future<Output = Result<Response<T>, Status>>,
    ) -> Result<T, Error> {
        match timeout(limit, reply).await {
            Ok(Ok(response)) => Ok(response.into_inner()),
            Ok(Err(status)) => Err(match Error::from_status(&status, self.target) {
                Error::Unreachable(_) => cannot_reach(self.target),
                e => e,
            }),
            Err(_) => Err(Error::Unreachable(format!(
                "LifeOS at {} did not answer within {} seconds. The program behind its \
                 menu bar icon may be stuck.",
                self.target.addr(),
                limit.as_secs()
            ))),
        }
    }
}

fn cannot_reach(target: Target) -> Error {
    Error::Unreachable(format!(
        "cannot reach the backups of LifeOS at {}. The program behind its menu bar icon looks after \
         them, so the icon has to be there. If it is, that LifeOS is older than this `lifeos`. \
         Update it.",
        target.addr()
    ))
}

#[derive(Debug, Serialize)]
struct BackupView {
    id: String,
    /// RFC 3339
    made_at: String,
    reason: String,
    bytes: i64,
    /// `made_at` for a person, on the clock of the Mac that made it.
    #[serde(skip)]
    time: String,
}

impl BackupView {
    fn new(backup: pb::Backup) -> Result<Self, Error> {
        let made_at = DateTime::parse_from_rfc3339(&backup.made_at)
            .map_err(|_| Error::unreadable("a time it cannot have"))?;
        Ok(BackupView {
            time: made_at.format("%Y-%m-%d %H:%M").to_string(),
            id: backup.id,
            made_at: backup.made_at,
            reason: backup.reason,
            bytes: backup.bytes,
        })
    }

    fn made(backup: Option<pb::Backup>) -> Result<Self, Error> {
        BackupView::new(backup.ok_or_else(|| Error::unreadable("no backup"))?)
    }

    /// Such as "60 KB" or "5.4 MB"
    fn size(&self) -> String {
        match self.bytes {
            ..1_000_000 => format!("{} KB", (self.bytes + 999) / 1000),
            bytes => format!("{:.1} MB", bytes as f64 / 1e6),
        }
    }
}

#[derive(Debug, Serialize)]
struct BackupsView {
    backups: Vec<BackupView>,
}

impl View for BackupsView {
    fn text(&self) -> String {
        if self.backups.is_empty() {
            return "No backups yet. `lifeos backup create` makes one.".to_owned();
        }
        let width = self.backups.iter().map(|backup| backup.id.len()).max();
        (self.backups.iter())
            .map(|backup| {
                let id = OneLine(&backup.id).to_string();
                let width = width.unwrap_or_default();
                format!("{id:width$}  {}  {}\n", backup.time, backup.size())
            })
            .collect()
    }
}

#[derive(Debug, Serialize)]
struct CreatedView {
    backup: BackupView,
}

impl View for CreatedView {
    fn text(&self) -> String {
        let id = OneLine(&self.backup.id);
        format!("Backed up LifeOS as {id}, {}.", self.backup.size())
    }
}

/// `backup` is absent when LifeOS went back to a file, and `file` otherwise.
#[derive(Debug, Serialize)]
struct RestoredView {
    backup: Option<BackupView>,
    file: Option<String>,
    before_restore: BackupView,
}

impl View for RestoredView {
    fn text(&self) -> String {
        let to = match (&self.backup, &self.file) {
            (Some(backup), _) => &backup.time,
            (None, file) => file.as_deref().unwrap_or("the backup"),
        };
        format!(
            "LifeOS is back to {}. How it was before is {}.",
            OneLine(to),
            OneLine(&self.before_restore.id)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_is_of_an_id_and_not_of_a_file() {
        for (raw, start) in [
            ("20261226-0912", "20261226-0912"),
            ("20261226-091200-daily.dump", "20261226-091200-daily"),
            (
                "20261226-091200-before-1.7.0",
                "20261226-091200-before-1.7.0",
            ),
        ] {
            assert_eq!(parse_start(raw).as_deref(), Ok(start));
        }
        for raw in ["202", "", "~/Desktop/a.dump", "Fri 26 Dec"] {
            assert!(parse_start(raw).unwrap_err().contains("--file"), "{raw}");
        }
    }
}
