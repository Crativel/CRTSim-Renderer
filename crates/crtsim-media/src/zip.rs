//! A zip archive written as its files come, each stored uncompressed: what this workspace puts
//! in one is PNGs, which are compressed already, and small text, so storing keeps this short
//! and free of dependencies. A browser page downloads several files as one through it.
use anyhow::{ensure, Context, Result};

/// The largest archive, in bytes: the format's own limit without its 64-bit extension.
const LIMIT: usize = u32::MAX as usize;

/// An archive being written.
#[derive(Default)]
pub struct Zip {
    archive: Vec<u8>,
    directory: Vec<u8>,
    count: u16,
}

impl Zip {
    /// Adds a file at `name`, whose folders are separated by `/`.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        ensure!(
            self.archive.len() + self.directory.len() + bytes.len() + 2 * name.len() + 200 < LIMIT,
            "The archive would be larger than 4 GB; export less at once"
        );
        let length = u16::try_from(name.len()).context("A file's name is too long")?;
        self.count = self
            .count
            .checked_add(1)
            .context("An archive holds at most 65,535 files; export less at once")?;
        let (crc, size) = (crc32fast::hash(bytes), bytes.len() as u32);
        let offset = self.archive.len() as u32;
        // Version 2.0, the names in UTF-8, stored, a zero time and the earliest date; the
        // checksum, sizes and name.
        let fields = |out: &mut Vec<u8>| {
            for field in [20_u16, 1 << 11, 0, 0, 0x21] {
                out.extend_from_slice(&field.to_le_bytes());
            }
            for field in [crc, size, size] {
                out.extend_from_slice(&field.to_le_bytes());
            }
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(&0_u16.to_le_bytes());
        };
        self.archive
            .extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
        fields(&mut self.archive);
        self.archive.extend_from_slice(name.as_bytes());
        self.archive.extend_from_slice(bytes);
        let directory = &mut self.directory;
        directory.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
        directory.extend_from_slice(&20_u16.to_le_bytes());
        fields(directory);
        // No comment, the first disk, no attributes, then where the file's header starts.
        for field in [0_u16, 0, 0] {
            directory.extend_from_slice(&field.to_le_bytes());
        }
        directory.extend_from_slice(&0_u32.to_le_bytes());
        directory.extend_from_slice(&offset.to_le_bytes());
        directory.extend_from_slice(name.as_bytes());
        Ok(())
    }

    /// The finished archive.
    pub fn finish(self) -> Vec<u8> {
        let Self {
            mut archive,
            directory,
            count,
        } = self;
        let start = archive.len() as u32;
        archive.extend_from_slice(&directory);
        archive.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
        for field in [0_u16, 0, count, count] {
            archive.extend_from_slice(&field.to_le_bytes());
        }
        archive.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        archive.extend_from_slice(&start.to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes());
        archive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_lists_its_files_and_where_each_starts() {
        let mut zip = Zip::default();
        zip.add("out/1.png", b"one").unwrap();
        zip.add("out/2.png", b"three").unwrap();
        let bytes = zip.finish();
        let end = bytes.len() - 22;
        assert_eq!(&bytes[end..end + 4], b"PK\x05\x06");
        assert_eq!(bytes[end + 10], 2);
        let mut at = u32::from_le_bytes(bytes[end + 16..end + 20].try_into().unwrap()) as usize;
        for (name, contents) in [("out/1.png", &b"one"[..]), ("out/2.png", b"three")] {
            assert_eq!(&bytes[at..at + 4], b"PK\x01\x02");
            let header = u32::from_le_bytes(bytes[at + 42..at + 46].try_into().unwrap()) as usize;
            assert_eq!(&bytes[header..header + 4], b"PK\x03\x04");
            assert_eq!(&bytes[header + 30..header + 39], name.as_bytes());
            assert_eq!(&bytes[header + 39..header + 39 + contents.len()], contents);
            at += 46 + name.len();
        }
        assert_eq!(at, end);
    }
}
