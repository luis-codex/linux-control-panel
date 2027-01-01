//! Lo que suena, por MPRIS, con `playerctl`.

use std::path::PathBuf;

use crate::domain::media::{MediaPort, NowPlaying, Transport};
use crate::domain::shared::service::{Changed, ServiceError, Watch};
use crate::infra::shared::process;

#[cfg(test)]
mod tests;

/// Estado, título, intérprete y carátula, separados por tabuladores.
const FORMAT: &str = "{{status}}\t{{title}}\t{{artist}}\t{{mpris:artUrl}}";

pub struct PlayerctlMedia;

impl MediaPort for PlayerctlMedia {
    fn read(&self) -> Result<Option<NowPlaying>, ServiceError> {
        match process::run("playerctl", &["metadata", "--format", FORMAT]) {
            Ok(said) => Ok(parse_track(&said)),
            // Sin reproductores `playerctl` sale con error: no es un fallo.
            Err(ServiceError::Failed { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn send(&self, action: Transport) -> Result<(), ServiceError> {
        let order = match action {
            Transport::Previous => "previous",
            Transport::PlayPause => "play-pause",
            Transport::Next => "next",
        };
        process::run("playerctl", &[order]).map(drop)
    }

    fn watch(&self, changed: Changed) -> Result<Watch, ServiceError> {
        let args = ["metadata", "--follow", "--format", FORMAT];
        process::follow("playerctl", &args, move |_| changed())
    }
}

/// Una línea con el formato [`FORMAT`]. `None`: no hay nada puesto.
fn parse_track(said: &str) -> Option<NowPlaying> {
    let mut fields = said.lines().next()?.split('\t');
    let status = fields.next()?.trim();
    let mut text = || fields.next().unwrap_or_default().trim().to_string();
    let (title, artist, artwork) = (text(), text(), text());
    if status.is_empty() || (title.is_empty() && artist.is_empty()) {
        return None;
    }
    Some(NowPlaying {
        title,
        artist,
        playing: status == "Playing",
        artwork: local_file(&artwork),
    })
}

/// La ruta de una dirección `file://`. Las carátulas remotas no se usan: habría que
/// descargarlas.
fn local_file(url: &str) -> Option<PathBuf> {
    let path = url.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let [first, tail @ ..] = rest {
        let escaped = (*first == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match escaped {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    path.starts_with('/').then(|| PathBuf::from(path))
}
