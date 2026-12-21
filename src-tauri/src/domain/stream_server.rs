use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use uuid::Uuid;

use super::audio::{content_type_for_path, read_embedded_artwork};
use super::store::LibraryStore;

const MAX_CONCURRENT_STREAMS: usize = 64;
const MAX_HTTP_HEADERS: usize = 32;
const MAX_HTTP_HEADER_BYTES: usize = 8192;

struct StreamSlotGuard(Arc<AtomicUsize>);

impl Drop for StreamSlotGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

pub struct AudioStreamServer {
    port: u16,
    token: String,
}

impl AudioStreamServer {
    pub fn start(store: Arc<LibraryStore>) -> Result<Self, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("Failed to bind local audio stream server: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed to inspect local audio stream address: {e}"))?
            .port();
        let token = Uuid::new_v4().to_string();
        let expected_token = token.clone();
        let active_streams = Arc::new(AtomicUsize::new(0));

        thread::Builder::new()
            .name("gordium-audio-server".to_owned())
            .spawn(move || {
                for stream in listener.incoming() {
                    let Ok(mut stream) = stream else {
                        continue;
                    };
                    let current = active_streams.fetch_add(1, Ordering::AcqRel);
                    if current >= MAX_CONCURRENT_STREAMS {
                        active_streams.fetch_sub(1, Ordering::AcqRel);
                        let _ = write_status(&mut stream, "503 Service Unavailable");
                        continue;
                    }
                    let guard = StreamSlotGuard(Arc::clone(&active_streams));
                    let store = Arc::clone(&store);
                    let expected_token = expected_token.clone();
                    let _ = thread::spawn(move || {
                        let _guard = guard;
                        let _ = handle_connection(stream, &store, &expected_token);
                    });
                }
            })
            .map_err(|e| format!("Failed to spawn local audio stream thread: {e}"))?;

        Ok(Self { port, token })
    }

    pub fn url_for_track(&self, track_id: &str) -> String {
        format!("http://127.0.0.1:{}/{}/{}", self.port, self.token, track_id)
    }

    pub fn artwork_base_url(&self) -> String {
        format!("http://127.0.0.1:{}/{}/artwork", self.port, self.token)
    }
}

fn parse_range_header(header_val: &str, total_len: u64) -> Option<(u64, u64)> {
    let spec = header_val.strip_prefix("bytes=")?;
    let (start_str, end_str) = spec.split_once('-')?;
    if total_len == 0 {
        return None;
    }
    if start_str.is_empty() {
        let suffix: u64 = end_str.parse().ok()?;
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_str.parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        end_str.parse::<u64>().ok()?.min(total_len - 1)
    };
    if end < start {
        return None;
    }
    Some((start, end))
}

fn write_status(stream: &mut TcpStream, status: &str) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )?;
    stream.flush()
}

fn handle_connection(
    mut stream: TcpStream,
    store: &LibraryStore,
    expected_token: &str,
) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_path = parts.next().unwrap_or("");

    let mut range_header: Option<String> = None;
    let mut total_header_bytes = request_line.len();
    if total_header_bytes > MAX_HTTP_HEADER_BYTES {
        return write_status(&mut stream, "431 Request Header Fields Too Large");
    }
    let mut header_count = 0usize;
    loop {
        let mut line = String::new();
        let bytes_read = reader.read_line(&mut line)?;
        if bytes_read == 0 {
            break;
        }
        total_header_bytes = total_header_bytes.saturating_add(bytes_read);
        if total_header_bytes > MAX_HTTP_HEADER_BYTES {
            return write_status(&mut stream, "431 Request Header Fields Too Large");
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        header_count += 1;
        if header_count > MAX_HTTP_HEADERS {
            return write_status(&mut stream, "431 Request Header Fields Too Large");
        }
        if let Some((name, val)) = trimmed.split_once(':')
            && name.eq_ignore_ascii_case("range")
        {
            range_header = Some(val.trim().to_owned());
        }
    }

    if method != "GET" && method != "HEAD" {
        return write_status(&mut stream, "405 Method Not Allowed");
    }

    let path_only = raw_path.split('?').next().unwrap_or("");
    let Some(stripped) = path_only.strip_prefix('/') else {
        return write_status(&mut stream, "404 Not Found");
    };
    let Some((token, rest)) = stripped.split_once('/') else {
        return write_status(&mut stream, "404 Not Found");
    };
    if token != expected_token || rest.is_empty() {
        return write_status(&mut stream, "404 Not Found");
    }

    if let Some(track_id) = rest.strip_prefix("artwork/") {
        if track_id.is_empty() || track_id.contains('/') {
            return write_status(&mut stream, "404 Not Found");
        }
        let Ok(file_path) = store.get_track_path(track_id) else {
            return write_status(&mut stream, "404 Not Found");
        };
        let Some((bytes, mime)) = read_embedded_artwork(&file_path) else {
            return write_status(&mut stream, "404 Not Found");
        };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\n\
             Content-Type: {mime}\r\n\
             Content-Length: {}\r\n\
             Cache-Control: private, max-age=3600\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Connection: close\r\n\r\n",
            bytes.len()
        )?;
        if method == "GET" {
            stream.write_all(&bytes)?;
        }
        return stream.flush();
    }

    let track_id = rest;
    if track_id.contains('/') {
        return write_status(&mut stream, "404 Not Found");
    }

    let Ok(file_path) = store.get_track_path(track_id) else {
        return write_status(&mut stream, "404 Not Found");
    };
    let Ok(mut file) = File::open(&file_path) else {
        return write_status(&mut stream, "404 Not Found");
    };
    let total_len = file.metadata()?.len();
    let content_type = content_type_for_path(&file_path);

    if let Some(range_val) = range_header {
        if let Some((start, end)) = parse_range_header(&range_val, total_len) {
            let chunk_len = end - start + 1;
            write!(
                stream,
                "HTTP/1.1 206 Partial Content\r\n\
                 Content-Type: {content_type}\r\n\
                 Accept-Ranges: bytes\r\n\
                 Content-Range: bytes {start}-{end}/{total_len}\r\n\
                 Content-Length: {chunk_len}\r\n\
                 Access-Control-Allow-Origin: *\r\n\
                 Connection: close\r\n\r\n"
            )?;
            if method == "GET" {
                file.seek(SeekFrom::Start(start))?;
                let mut limited = file.take(chunk_len);
                std::io::copy(&mut limited, &mut stream)?;
            }
            return stream.flush();
        }
        return write_status(&mut stream, "416 Range Not Satisfiable");
    }

    write!(
        stream,
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {content_type}\r\n\
         Accept-Ranges: bytes\r\n\
         Content-Length: {total_len}\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Connection: close\r\n\r\n"
    )?;
    if method == "GET" {
        std::io::copy(&mut file, &mut stream)?;
    }
    stream.flush()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::Arc;

    use uuid::Uuid;

    use super::AudioStreamServer;
    use crate::domain::store::LibraryStore;
    use crate::domain::test_fixtures::write_wav;

    #[test]
    fn streams_full_range_and_rejects_wrong_token() {
        let base = std::env::temp_dir().join(format!("gordium-stream-{}", Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        let audio_dir = base.join("audio");
        let wav_path = audio_dir.join("tone.wav");
        write_wav(&wav_path, 0.5, 440.0, 22_050);

        let store = Arc::new(LibraryStore::open(base.join("state.json")).unwrap());
        let (_, snap) = store.import_root(audio_dir.to_str().unwrap()).unwrap();
        let track_id = snap.tracks[0].id.clone();

        let server = AudioStreamServer::start(Arc::clone(&store)).unwrap();
        let addr = format!("127.0.0.1:{}", server.port);

        // 1. Wrong token rejected with 404.
        let mut s = TcpStream::connect(&addr).unwrap();
        write!(
            s,
            "GET /wrong-token/{track_id} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = Vec::new();
        s.read_to_end(&mut resp).unwrap();
        assert!(String::from_utf8_lossy(&resp).starts_with("HTTP/1.1 404"));

        // 2. Full GET returns 200 OK with full file length.
        let mut s2 = TcpStream::connect(&addr).unwrap();
        write!(
            s2,
            "GET /{}/{track_id} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n",
            server.token
        )
        .unwrap();
        let mut resp2 = Vec::new();
        s2.read_to_end(&mut resp2).unwrap();
        let header_end = resp2.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert!(String::from_utf8_lossy(&resp2[..header_end]).starts_with("HTTP/1.1 200 OK"));
        assert_eq!(
            resp2.len() - header_end,
            fs::metadata(&wav_path).unwrap().len() as usize
        );

        // 3. Range GET returns 206 Partial Content with exact 100 bytes.
        let mut s3 = TcpStream::connect(&addr).unwrap();
        write!(
            s3,
            "GET /{}/{track_id} HTTP/1.1\r\nHost: {addr}\r\nRange: bytes=0-99\r\nConnection: close\r\n\r\n",
            server.token
        )
        .unwrap();
        let mut resp3 = Vec::new();
        s3.read_to_end(&mut resp3).unwrap();
        let header_end3 = resp3.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert!(
            String::from_utf8_lossy(&resp3[..header_end3])
                .starts_with("HTTP/1.1 206 Partial Content")
        );
        assert_eq!(resp3.len() - header_end3, 100);

        let _ = fs::remove_dir_all(&base);
    }
}
