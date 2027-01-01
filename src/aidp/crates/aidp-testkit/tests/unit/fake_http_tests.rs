use super::*;

#[test]
fn the_server_reads_headers_and_body_and_answers_a_slow_client() {
    let (url, handle) = serve_once(json_response("200 OK", "{}"));
    let address = url.trim_start_matches("http://").to_string();
    let mut client = TcpStream::connect(address).unwrap();
    client
        .write_all(b"POST /x HTTP/1.1\r\nContent-Length: 6\r\n\r\nabc")
        .unwrap();
    std::thread::sleep(Duration::from_millis(50));
    client.write_all(b"def").unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    assert!(answer.ends_with("{}"), "{answer}");
    let request = handle.join().unwrap();
    assert!(request.head.starts_with("POST /x "), "{request:?}");
    assert_eq!(request.body, "abcdef");
}
