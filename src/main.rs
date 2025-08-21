#[allow(unused_imports)]
use std::net::UdpSocket;

use codecrafters_dns_server::dns::*;

fn main() {
    let udp_socket = UdpSocket::bind("127.0.0.1:2053").expect("Failed to bind to address");
    let mut buf = [0; 512];

    loop {
        match udp_socket.recv_from(&mut buf) {
            Ok((size, source)) => {
                println!("Received {} bytes from {}", size, source);
                eprintln!("Message Octets: {}", hex::encode(&buf[..size]));
                let incoming_message =
                    Message::try_from_bytes(&buf).expect("expected valid incoming message");
                // Create Response
                let mut response = incoming_message.response_message();
                let mut answers = vec![];
                for q in response.question() {
                    answers.push(Answer::from_question(q, vec![8, 8, 8, 8]));
                }
                for a in answers {
                    response.add_answer(a);
                }
                let bytes_written = udp_socket
                    .send_to(&response.as_bytes(), source)
                    .expect("Failed to send message");
                eprintln!("Wrote {bytes_written} bytes");
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
