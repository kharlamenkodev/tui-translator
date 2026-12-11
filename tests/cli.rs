//! Black-box tests of the compiled `tran` CLI.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

struct MockResponse {
    status: &'static str,
    retry_after: Option<&'static str>,
    body: &'static str,
}

/// Minimal offline HTTP/1.1 stub routing `/google*` and `/mymemory*` requests.
struct MockServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start(google: MockResponse, mymemory: MockResponse) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        listener
            .set_nonblocking(true)
            .expect("set mock listener nonblocking");
        let base_url = format!("http://{}", listener.local_addr().expect("local address"));
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !stop_flag.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => serve_connection(stream, &google, &mymemory),
                    Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url,
            stop,
            handle: Some(handle),
        }
    }

    fn command(&self, text: &str) -> assert_cmd::Command {
        let mut cmd = assert_cmd::Command::cargo_bin("tran")
            .expect("tran binary is built for integration tests");
        cmd.env("TRAN_GOOGLE_ENDPOINT", format!("{}/google", self.base_url))
            .env(
                "TRAN_MYMEMORY_ENDPOINT",
                format!("{}/mymemory", self.base_url),
            )
            .arg(text);
        cmd
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve_connection(mut stream: TcpStream, google: &MockResponse, mymemory: &MockResponse) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let mut request = Vec::new();
    let mut chunk = [0u8; 2048];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 16_384 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&chunk[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let response = if path.starts_with("/google") {
        google
    } else {
        mymemory
    };
    let retry_after = response
        .retry_after
        .map(|secs| format!("Retry-After: {secs}\r\n"))
        .unwrap_or_default();
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: application/json\r\n{retry_after}Content-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(response.body.as_bytes());
    let _ = stream.flush();
}

#[test]
fn no_arguments_without_a_tty_prints_usage_and_exits_2() {
    let output = assert_cmd::Command::cargo_bin("tran")
        .expect("tran binary is built for integration tests")
        .assert()
        .failure()
        .code(2)
        .stderr("usage: tran <text> (interactive REPL requires a terminal)\n");
    assert!(output.get_output().stdout.is_empty());
}

#[test]
fn translates_via_the_mock_backend() {
    let server = MockServer::start(
        MockResponse {
            status: "200 OK",
            retry_after: None,
            body: r#"[[["ОтГугла","Hello",null,null,1]],null,"en"]"#,
        },
        MockResponse {
            status: "200 OK",
            retry_after: None,
            body: r#"{"responseStatus":200,"responseData":{"translatedText":"ОтMyMemory"}}"#,
        },
    );
    server
        .command("Hello")
        .assert()
        .success()
        .stdout("ОтГугла\n");
}

#[test]
fn falls_back_to_mymemory_when_google_fails() {
    let server = MockServer::start(
        MockResponse {
            status: "500 Internal Server Error",
            retry_after: None,
            body: "{}",
        },
        MockResponse {
            status: "200 OK",
            retry_after: None,
            body: r#"{"responseStatus":200,"responseData":{"translatedText":"Здравствуйте"}}"#,
        },
    );
    server
        .command("Hello")
        .assert()
        .success()
        .stdout("Здравствуйте\n");
}

#[test]
fn prints_a_rate_limited_error_when_all_fail() {
    let server = MockServer::start(
        MockResponse {
            status: "429 Too Many Requests",
            retry_after: None,
            body: "{}",
        },
        MockResponse {
            status: "429 Too Many Requests",
            retry_after: Some("5"),
            body: "{}",
        },
    );
    let assert = server.command("Hello").assert().failure().code(1);
    let output = assert.get_output();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.stdout.is_empty() && stderr.contains("rate limited") && stderr.contains("Some(5s)")
    );
}
