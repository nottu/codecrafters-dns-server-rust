use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    str::FromStr,
};

use anyhow::Context;
use codecrafters_dns_server::dns::*;

use clap::Parser;

#[derive(Debug, Parser)]
struct Args {
    #[arg(long)]
    resolver: Option<String>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    match args.resolver {
        Some(addr) => {
            let mut forwarder = DnsForwarder::new("127.0.0.1:2053", &addr);
            forwarder.start()
        }
        None => Ok(start_no_resolver()),
    }
}

fn start_no_resolver() {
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

struct DnsForwarder {
    listen_socket: UdpSocket,
    resolver: SocketAddr,
}

impl DnsForwarder {
    fn new(self_addr: &str, resolver: &str) -> Self {
        eprint!("Creating DNS Forwarder with listener {self_addr} and forwarder {resolver}");
        let listen_socket = UdpSocket::bind(self_addr).expect("Failed to bind to address");
        let mut resolver_parts = resolver.split(":");
        let resolver: SocketAddr = SocketAddrV4::new(
            Ipv4Addr::from_str(resolver_parts.next().expect("Expected One part"))
                .expect("Expected valid resolver address"),
            resolver_parts
                .next()
                .expect("Expected a port")
                .parse::<u16>()
                .expect("expected u16 port"),
        )
        .into();
        Self {
            listen_socket,
            resolver,
        }
    }

    // TODO: Process multiple requests at the same time.
    // * Make Async
    fn start(&mut self) -> anyhow::Result<()> {
        let mut buf = [0; 512];
        loop {
            let (size, source) = self
                .listen_socket
                .recv_from(&mut buf)
                .context("Error receiving data")?;

            println!("Received {} bytes from {}", size, source);
            eprintln!("Message Octets: {}", hex::encode(&buf[..size]));

            // read initial request
            let incoming_message =
                Message::try_from_bytes(&buf).expect("expected valid incoming message");

            // forward request to resolver
            let messages = incoming_message.split();
            eprintln!("Forwarding {} messages", messages.len());
            let mut response = incoming_message.response_message();
            for m in messages {
                let bytes_written = self
                    .listen_socket
                    .send_to(&m.as_bytes(), self.resolver)
                    .context("Failed to send message")?;
                eprintln!("Wrote {bytes_written} bytes");
                // get response
                let (size, _) = self
                    .listen_socket
                    .recv_from(&mut buf)
                    .context("Error receiving data")?;
                eprintln!("Resolver Message Octets: {}", hex::encode(&buf[..size]));
                let resolver_response =
                    Message::try_from_bytes(&buf).expect("expected valid incoming message");
                dbg!(&resolver_response);
                // extract answer
                for a in resolver_response.answers() {
                    response.add_answer(a.to_owned());
                }
            }

            // write to requester
            eprintln!("Responding to requester: {source:?}");
            let bytes_written = self
                .listen_socket
                .send_to(&response.as_bytes(), source)
                .context("Failed to send message")?;
            eprintln!("Wrote {bytes_written} bytes");
        }
    }
}
