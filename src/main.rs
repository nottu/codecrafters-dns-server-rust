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
                let incoming_message =
                    Message::try_from_bytes(&buf).expect("expected valid incoming message");
                // Create Response
                let mut response = incoming_message.response_message();
                let answer = Answer {
                    name: Domain::from_string("codecrafters.io"),
                    _type: AnswerType::A,
                    class: Class::IN,
                    time_to_live: 60,
                    data: vec![8, 8, 8, 8],
                };
                response.add_answer(answer);
                let bytes_written = udp_socket
                    .send_to(&response.as_bytes(), source)
                    .expect("Failed to send message");
                eprint!("Wrote {bytes_written} bytes");
            }
            Err(e) => {
                eprintln!("Error receiving data: {}", e);
                break;
            }
        }
    }
}
