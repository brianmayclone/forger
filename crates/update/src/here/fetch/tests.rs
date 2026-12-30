//! A signed local release. The "program" is inert test data and never starts.
use super::*;
use ed25519_compact::{KeyPair, Seed};
use flate2::{write::GzEncoder, Compression};
use std::io::{self, BufRead, BufReader, Write};
use std::net::TcpListener;
use std::time::Duration;

fn reply(listener: &TcpListener, expected: &str, body: &[u8]) -> io::Result<()> {
    let (mut client, _) = listener.accept()?;
    client.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut lines = BufReader::new(&client).lines();
    assert_eq!(lines.next().unwrap()?, format!("{expected} HTTP/1.1"));
    for line in lines {
        if line?.is_empty() {
            break;
        }
    }
    if expected == "HEAD /latest" {
        write!(client, "HTTP/1.1 302 Found\r\nLocation: /tag/v2.0.0\r\n")?;
    } else {
        write!(client, "HTTP/1.1 200 OK\r\n")?;
    }
    write!(client, "Content-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
    client.write_all(body)
}

#[test]
fn corrupt_download_then_retry_stages_only_the_verified_program() -> io::Result<()> {
    // Keep the archive larger than the read buffer even on a fast loopback.
    let content = vec![42u8; 150_000];
    let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::none()));
    let mut header = tar::Header::new_gnu();
    header.set_mode(0o644);
    header.set_size(content.len() as u64);
    tar.append_data(&mut header, format!("release/{}", launch::PROGRAM), &content[..])?;
    let archive = tar.into_inner()?.finish()?;
    let total = archive.len() as u64;
    let system = std::env::consts::OS;
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let name = format!("forger-{system}-{arch}.tar.gz");
    let list = format!("v2.0.0\n{:x}  {name}\n", Sha256::digest(&archive));
    let pair = KeyPair::from_seed(Seed::new([7; 32]));
    let signature = pair.sk.sign(list.as_bytes(), None);
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let home = format!("http://{}", listener.local_addr()?);
    let server = std::thread::spawn(move || -> io::Result<()> {
        let mut damaged = archive.clone();
        damaged[100] ^= 1;
        for body in [&damaged, &archive] {
            reply(&listener, "HEAD /latest", &[])?;
            reply(&listener, "GET /download/v2.0.0/update.txt", list.as_bytes())?;
            reply(&listener, "GET /download/v2.0.0/update.sig", signature.as_ref())?;
            reply(&listener, &format!("GET /download/v2.0.0/{name}"), body)?;
        }
        Ok(())
    });

    let pid = std::process::id();
    let place = Place(std::env::temp_dir().join(format!("forger-fetch-{pid}")));
    fs::create_dir(&place.0)?;
    let work = place.0.join(format!("work-{pid}"));
    let own = Tag::read("v1.0.0").unwrap();
    for retry in [false, true] {
        let mut steps = Vec::new();
        let mut sizes = Vec::new();
        let result = check(&home, &place, own, &pair.pk, &mut |status| {
            assert!(!place.0.join("next").exists());
            if let Status::Downloading { bytes, total: length } = status {
                assert_eq!(fs::metadata(work.join("archive")).unwrap().len(), bytes);
                assert_eq!(length, (bytes > 0).then_some(total));
                sizes.push(bytes);
            } else {
                steps.push(status);
            }
        });
        assert_eq!(sizes.first(), Some(&0));
        assert_eq!(sizes.last(), Some(&total));
        assert!(sizes.len() >= 3 && sizes.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(!work.try_exists()?);
        assert!(!place.0.join("current").try_exists()?);
        if retry {
            assert_eq!(result, Ok(Some("v2.0.0".into())));
            assert_eq!(steps, [Status::Verifying, Status::Unpacking]);
            assert_eq!(place.waiting(), Tag::read("v2.0.0"));
            assert_eq!(fs::read(place.0.join("next").join(launch::PROGRAM))?, content);
        } else {
            assert_eq!(result, Err(Failure::Verify));
            assert_eq!(steps, [Status::Verifying]);
            assert!(!place.0.join("next").try_exists()?);
        }
    }
    server.join().unwrap()?;
    fs::remove_dir_all(place.0)
}
