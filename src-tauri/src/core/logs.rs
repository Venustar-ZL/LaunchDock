use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::core::models::LogChunk;

const INITIAL_TAIL_BYTES: u64 = 64 * 1024;
const MAX_DELTA_BYTES: u64 = 128 * 1024;

pub fn read_log_chunk(path_opt: Option<&str>, offset: Option<u64>) -> Result<LogChunk, String> {
    let Some(path_str) = path_opt.filter(|s| !s.trim().is_empty()) else {
        return Ok(LogChunk {
            path: None,
            exists: false,
            content: String::new(),
            offset: 0,
            file_size: 0,
            truncated: false,
            reset: false,
        });
    };

    let path = Path::new(path_str);
    if !path.exists() {
        return Ok(LogChunk {
            path: Some(path_str.to_string()),
            exists: false,
            content: String::new(),
            offset: 0,
            file_size: 0,
            truncated: false,
            reset: false,
        });
    }

    let mut file = File::open(path).map_err(|e| format!("Failed to open log file {path_str}: {e}"))?;
    let file_size = file
        .metadata()
        .map_err(|e| format!("Failed to stat log file {path_str}: {e}"))?
        .len();

    let (start_pos, truncated, reset) = match offset {
        None => {
            if file_size > INITIAL_TAIL_BYTES {
                (file_size - INITIAL_TAIL_BYTES, true, true)
            } else {
                (0, false, true)
            }
        }
        Some(prev) if prev > file_size => {
            // File was truncated or rotated
            if file_size > INITIAL_TAIL_BYTES {
                (file_size - INITIAL_TAIL_BYTES, true, true)
            } else {
                (0, false, true)
            }
        }
        Some(prev) if prev == file_size => {
            return Ok(LogChunk {
                path: Some(path_str.to_string()),
                exists: true,
                content: String::new(),
                offset: file_size,
                file_size,
                truncated: false,
                reset: false,
            });
        }
        Some(prev) => {
            let delta = file_size - prev;
            if delta > MAX_DELTA_BYTES {
                (file_size - MAX_DELTA_BYTES, true, false)
            } else {
                (prev, false, false)
            }
        }
    };

    file.seek(SeekFrom::Start(start_pos))
        .map_err(|e| format!("Failed to seek log file: {e}"))?;

    let to_read = (file_size - start_pos) as usize;
    let mut buf = vec![0u8; to_read];
    let n = file
        .read(&mut buf)
        .map_err(|e| format!("Failed to read log file: {e}"))?;
    buf.truncate(n);

    // If we jumped into the middle of the file, drop the first partial line for clean display.
    let slice = if truncated {
        if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
            &buf[pos + 1..]
        } else {
            &buf[..]
        }
    } else {
        &buf[..]
    };

    let content = String::from_utf8_lossy(slice).into_owned();

    Ok(LogChunk {
        path: Some(path_str.to_string()),
        exists: true,
        content,
        offset: start_pos + n as u64,
        file_size,
        truncated,
        reset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn tails_incrementally_and_handles_truncation() {
        let mut tmp = NamedTempFile::new().unwrap();
        writeln!(tmp, "line 1").unwrap();
        tmp.flush().unwrap();
        let path = tmp.path().to_str().unwrap().to_string();

        let first = read_log_chunk(Some(&path), None).unwrap();
        assert!(first.exists);
        assert_eq!(first.content, "line 1\n");
        assert!(first.reset);

        writeln!(tmp, "line 2").unwrap();
        tmp.flush().unwrap();
        let second = read_log_chunk(Some(&path), Some(first.offset)).unwrap();
        assert_eq!(second.content, "line 2\n");
        assert!(!second.reset);

        // Simulate truncation / rotation
        std::fs::write(&path, "fresh\n").unwrap();
        let rotated = read_log_chunk(Some(&path), Some(second.offset)).unwrap();
        assert!(rotated.reset);
        assert_eq!(rotated.content, "fresh\n");
    }
}
