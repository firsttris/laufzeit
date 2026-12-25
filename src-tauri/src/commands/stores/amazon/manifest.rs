//! The file list Nile keeps of each installed game (`manifests/<id>`, as
//! Amazon sends it), to see for ourselves whether a download is complete:
//! Nile ends with 0 and lists the game as installed whatever became of its
//! files.
//!
//! It's four bytes with the length of a header, the header, and the list
//! itself, compressed. Both are protocol buffers, of which this reads the
//! few fields it needs.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use sha2::{Digest, Sha256};

/// More than the list of any game is.
const MAX_LIST_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct ManifestFile {
    /// Inside the game's folder.
    pub path: PathBuf,
    pub size: u64,
    /// `None` for an algorithm other than SHA-256.
    pub sha256: Option<Vec<u8>>,
}

/// A field's value; numbers and bytes are all there are here.
enum Value<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// The fields of a message, by their number.
fn fields(mut message: &[u8]) -> Option<Vec<(u64, Value<'_>)>> {
    fn number(message: &mut &[u8]) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let (byte, rest) = message.split_first()?;
            *message = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
    let mut found = Vec::new();
    while !message.is_empty() {
        let key = number(&mut message)?;
        let value = match key & 7 {
            0 => Value::Number(number(&mut message)?),
            2 => {
                let length = usize::try_from(number(&mut message)?).ok()?;
                let (bytes, rest) = message.split_at_checked(length)?;
                message = rest;
                Value::Bytes(bytes)
            }
            _ => return None,
        };
        found.push((key >> 3, value));
    }
    Some(found)
}

fn bytes<'a>(fields: &[(u64, Value<'a>)], wanted: u64) -> Vec<&'a [u8]> {
    fields
        .iter()
        .filter_map(|(number, value)| match value {
            Value::Bytes(bytes) if *number == wanted => Some(*bytes),
            _ => None,
        })
        .collect()
}

fn number(fields: &[(u64, Value<'_>)], wanted: u64) -> u64 {
    fields
        .iter()
        .find_map(|(number, value)| match value {
            Value::Number(value) if *number == wanted => Some(*value),
            _ => None,
        })
        .unwrap_or(0)
}

fn parse_file(message: &[u8]) -> Option<ManifestFile> {
    let file = fields(message)?;
    let path = std::str::from_utf8(bytes(&file, 1).first()?).ok()?;
    let path = PathBuf::from(path.replace('\\', "/"));
    let inside = path
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    let hash = fields(bytes(&file, 5).first()?)?;
    let sha256 = (number(&hash, 1) == 0)
        .then(|| bytes(&hash, 2).first().map(|value| value.to_vec()))
        .flatten();
    inside.then_some(ManifestFile {
        path,
        size: number(&file, 3),
        sha256,
    })
}

/// The game's files; `None` for a list this can't read.
pub fn parse_manifest(raw: &[u8]) -> Option<Vec<ManifestFile>> {
    let (length, rest) = raw.split_first_chunk::<4>()?;
    let (header, body) = rest.split_at_checked(u32::from_be_bytes(*length) as usize)?;
    let header = fields(header)?;
    let compressed = bytes(&header, 1)
        .first()
        .is_some_and(|settings| fields(settings).is_some_and(|settings| number(&settings, 1) == 1));
    let list = if compressed {
        let decoder = xz2::stream::Stream::new_auto_decoder(u64::MAX, 0).ok()?;
        let mut list = Vec::new();
        xz2::read::XzDecoder::new_stream(body, decoder)
            .take(MAX_LIST_BYTES)
            .read_to_end(&mut list)
            .ok()?;
        list
    } else {
        body.to_vec()
    };
    // The first package is the game, which is all Nile looks at too.
    let list = fields(&list)?;
    let package = fields(bytes(&list, 1).first()?)?;
    bytes(&package, 2).into_iter().map(parse_file).collect()
}

/// Where Nile keeps the list of a game.
pub fn manifest_path(files_dir: &Path, id: &str) -> PathBuf {
    files_dir.join("manifests").join(id)
}

pub fn read_manifest(files_dir: &Path, id: &str) -> Option<Vec<ManifestFile>> {
    parse_manifest(&fs::read(manifest_path(files_dir, id)).ok()?)
}

/// The files that differ from `before`, the list of the version there was. A
/// game may change files of its own, so only what a download brought is
/// expected to be as it was sent.
pub fn changed_files(
    files: Vec<ManifestFile>,
    before: Option<Vec<ManifestFile>>,
) -> Vec<ManifestFile> {
    let before: HashMap<PathBuf, Option<Vec<u8>>> = before
        .into_iter()
        .flatten()
        .map(|file| (file.path, file.sha256))
        .collect();
    files
        .into_iter()
        .filter(|file| before.get(&file.path) != Some(&file.sha256))
        .collect()
}

/// Whether a file is there in full.
fn has_its_size(file: &ManifestFile, game_dir: &Path) -> bool {
    fs::metadata(game_dir.join(&file.path))
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() == file.size)
}

/// Whether a file is as Amazon has it, as far as that can be told.
pub fn is_complete(file: &ManifestFile, game_dir: &Path) -> bool {
    has_its_size(file, game_dir) && (file.sha256.is_none() || is_intact(file, game_dir))
}

/// Whether a file is as Amazon has it; one that can't be checked counts as
/// not.
pub fn is_intact(file: &ManifestFile, game_dir: &Path) -> bool {
    has_its_size(file, game_dir)
        && file.sha256.as_ref().is_some_and(|expected| {
            let mut hasher = Sha256::new();
            fs::File::open(game_dir.join(&file.path))
                .and_then(|file| hash(file, &mut hasher))
                .is_ok_and(|()| hasher.finalize().as_slice() == expected.as_slice())
        })
}

fn hash(mut file: fs::File, hasher: &mut Sha256) -> io::Result<()> {
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        hasher.update(&buffer[..read]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    fn varint(mut value: u64) -> Vec<u8> {
        let mut bytes = Vec::new();
        while value >= 0x80 {
            bytes.push(value as u8 | 0x80);
            value >>= 7;
        }
        bytes.push(value as u8);
        bytes
    }

    fn field(number: u64, value: &[u8]) -> Vec<u8> {
        [
            varint(number << 3 | 2),
            varint(value.len() as u64),
            value.to_vec(),
        ]
        .concat()
    }

    fn count(number: u64, value: u64) -> Vec<u8> {
        [varint(number << 3), varint(value)].concat()
    }

    /// A list of files as Amazon sends it.
    pub(crate) fn manifest(files: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<u8> = files
            .iter()
            .flat_map(|(path, content)| {
                let hash = field(2, &Sha256::digest(content));
                let file = [
                    field(1, path.as_bytes()),
                    count(2, 0o644),
                    count(3, content.len() as u64),
                    field(4, b"2020-01-01"),
                    field(5, &hash),
                ];
                field(2, &file.concat())
            })
            .collect();
        let list = field(1, &[field(1, b"game"), files].concat());
        let options = xz2::stream::LzmaOptions::new_preset(6).unwrap();
        let encoder = xz2::stream::Stream::new_lzma_encoder(&options).unwrap();
        let mut packed = xz2::write::XzEncoder::new_stream(Vec::new(), encoder);
        packed.write_all(&list).unwrap();
        let header = [field(1, &count(1, 1)), field(3, &field(2, b"signature"))].concat();
        let length = (header.len() as u32).to_be_bytes();
        [&length[..], &header, &packed.finish().unwrap()].concat()
    }

    #[test]
    fn reads_amazons_list_of_files() {
        let files =
            parse_manifest(&manifest(&[("bin\\game.exe", b"exe"), ("empty.txt", b"")])).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, Path::new("bin/game.exe"));
        assert_eq!((files[0].size, files[1].size), (3, 0));
        assert_eq!(
            files[0].sha256.as_ref().unwrap()[..],
            Sha256::digest(b"exe")[..]
        );
        assert_eq!(parse_manifest(b"\0\0"), None);
        assert_eq!(parse_manifest(b"\0\0\0\x05abc"), None);
        assert_eq!(parse_manifest(&manifest(&[("../../x", b"")])), None);
    }

    #[test]
    fn tells_broken_files_from_complete_ones() {
        let dir = tempfile::tempdir().unwrap();
        let file = parse_manifest(&manifest(&[("a.bin", b"12345")]))
            .unwrap()
            .remove(0);
        assert!(!has_its_size(&file, dir.path()));
        fs::write(dir.path().join("a.bin"), "123").unwrap();
        assert!(!has_its_size(&file, dir.path()));
        fs::write(dir.path().join("a.bin"), "54321").unwrap();
        assert!(has_its_size(&file, dir.path()) && !is_intact(&file, dir.path()));
        fs::write(dir.path().join("a.bin"), "12345").unwrap();
        assert!(is_intact(&file, dir.path()));
    }

    #[test]
    fn an_update_is_only_judged_by_what_it_brought() {
        let before = parse_manifest(&manifest(&[("a", b"1"), ("settings.ini", b"x")]));
        let after = parse_manifest(&manifest(&[
            ("a", b"2"),
            ("settings.ini", b"x"),
            ("b", b""),
        ]));
        let changed = changed_files(after.unwrap(), before);
        let paths: Vec<_> = changed
            .iter()
            .map(|file| file.path.display().to_string())
            .collect();
        assert_eq!(paths, ["a", "b"]);
    }
}
