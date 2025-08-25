use anyhow::{anyhow, Ok};
use bytes::BufMut;

#[derive(Debug, Default, Clone)]
pub struct Message {
    pub header: Header,
    questions: Vec<Question>,
    answers: Vec<Answer>,
}

impl Message {
    pub fn try_from_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
        // TODO: there must be a min size required...
        if bytes.len() < Header::HEADER_SIZE {
            return Err(anyhow!("Not Enough bytes for Header"));
        }
        let header = Header::try_from_bytes(&bytes[..Header::HEADER_SIZE])?;

        let mut offset = Header::HEADER_SIZE;
        let mut questions = Vec::with_capacity(header.qd_count as usize);
        for _ in 0..header.qd_count {
            let (question, bytes_read) = Question::try_from_bytes(&bytes, offset)?;
            questions.push(question);
            offset += bytes_read;
        }

        // TODO: parse answers section
        let mut answers = Vec::with_capacity(header.an_count as usize);
        for _ in 0..header.an_count {
            let (answer, bytes_read) = Answer::try_from_bytes(&bytes, offset)?;
            answers.push(answer);
            offset += bytes_read;
        }

        Ok(Self {
            header,
            questions,
            answers,
        })
    }

    pub fn as_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![];
        bytes.put_slice(&self.header.as_bytes());
        for q in &self.questions {
            bytes.put_slice(&q.as_bytes());
        }
        for a in &self.answers {
            bytes.put_slice(&a.as_bytes());
        }
        bytes
    }

    pub fn add_answer(&mut self, answer: Answer) {
        self.answers.push(answer);
        self.header.an_count += 1;
    }

    /// Creates a response message from a query message
    pub fn response_message(mut self) -> Self {
        self.header.set_qr(true);
        // Not sure if we do need to clear these fields...
        self.header.set_aa(false);
        self.header.set_tc(false);
        self.header.set_ra(false);
        self.header
            .set_rcode(if self.header.get_opcode() == 0 { 0 } else { 4 });

        self.header.an_count = 0;
        self.header.ns_count = 0;
        self.header.ar_count = 0;

        self.answers = vec![];
        self
    }

    // splits into Messages with a single question
    pub fn split(&self) -> Vec<Self> {
        let mut header_base = self.header.clone();
        header_base.qd_count = 1;

        self.question()
            .iter()
            .map(|q| Self {
                header: header_base,
                questions: vec![q.to_owned()],
                answers: vec![],
            })
            .collect()
    }

    pub fn question(&self) -> &[Question] {
        &self.questions
    }
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }

    pub fn id(&self) -> u16 {
        self.header.id
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Header {
    id: u16,
    /// 1 bit: Query Response Indicator (0: Query, 1: Response)
    /// 4 bit: Operation Code, query message type
    /// 1 bit: Authoritative Answer (1 if sever "owns" the domain queried)
    /// 1 bit: Truncation (1 if message > 512 bytes, always 0 in UDP)
    /// 1 bit: Recursion Desired
    /// 1 bit: Recursion Available
    /// 3 bit: DNSSEC query reserved
    /// 4 bit: Response Code (Response Status)
    flags: u16,
    /// Question count
    qd_count: u16,
    /// Answer count
    an_count: u16,
    /// Authority record count
    ns_count: u16,
    /// Additional record count
    ar_count: u16,
}

impl Default for Header {
    fn default() -> Self {
        debug_assert_eq!(std::mem::size_of::<Self>(), 12);
        Self {
            id: 1234,
            flags: 1 << 15,
            qd_count: 0,
            an_count: 0,
            ns_count: 0,
            ar_count: 0,
        }
    }
}

impl Header {
    const HEADER_SIZE: usize = 12;
    // Bit accessors
    /// Set Query Response flag, false is query, true is response
    pub fn set_qr(&mut self, is_response: bool) {
        if is_response {
            self.flags |= 1 << 15;
        } else {
            self.flags &= !(1 << 15);
        }
    }

    /// Set Operation Code or Query Message Type
    pub fn set_opcode(&mut self, opcode: u8) {
        assert!(opcode <= 0b1111, "Opcode out of range");
        self.flags &= !(0b1111 << 11);
        self.flags |= (opcode as u16) << 11;
    }

    pub fn get_opcode(&self) -> u8 {
        let op_code = (self.flags >> 11) & 0b1111;
        op_code as u8
    }

    /// Set Authoritative Answer
    pub fn set_aa(&mut self, is_authoritative: bool) {
        if is_authoritative {
            self.flags |= 1 << 10;
        } else {
            self.flags &= !(1 << 10);
        }
    }

    /// Set Truncation
    pub fn set_tc(&mut self, is_truncated: bool) {
        if is_truncated {
            self.flags |= 1 << 9;
        } else {
            self.flags &= !(1 << 9);
        }
    }

    /// Set Recursion Desired
    pub fn set_rd(&mut self, is_desired: bool) {
        if is_desired {
            self.flags |= 1 << 8;
        } else {
            self.flags &= !(1 << 8);
        }
    }

    /// Set Recursion Available
    pub fn set_ra(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 7;
        } else {
            self.flags &= !(1 << 7);
        }
    }

    /// Set Response Code
    pub fn set_rcode(&mut self, value: u8) {
        self.flags &= !0b1111; // Clear lowest 4 bits
        self.flags |= (value & 0b1111) as u16;
    }

    pub fn as_bytes(&self) -> [u8; Self::HEADER_SIZE] {
        debug_assert_eq!(std::mem::size_of::<Self>(), Self::HEADER_SIZE);

        let mut buf = [0u8; Self::HEADER_SIZE];

        buf[0..2].copy_from_slice(&self.id.to_be_bytes());
        buf[2..4].copy_from_slice(&self.flags.to_be_bytes());
        buf[4..6].copy_from_slice(&self.qd_count.to_be_bytes());
        buf[6..8].copy_from_slice(&self.an_count.to_be_bytes());
        buf[8..10].copy_from_slice(&self.ns_count.to_be_bytes());
        buf[10..12].copy_from_slice(&self.ar_count.to_be_bytes());

        buf
    }

    pub fn try_from_bytes(bytes: &[u8]) -> anyhow::Result<Self> {
        if bytes.len() != Self::HEADER_SIZE {
            return Err(anyhow!(
                "Expected {} bytes, got {}",
                Self::HEADER_SIZE,
                bytes.len()
            ));
        }
        Ok(Self {
            id: u16::from_be_bytes([bytes[0], bytes[1]]),
            flags: u16::from_be_bytes([bytes[2], bytes[3]]),
            qd_count: u16::from_be_bytes([bytes[4], bytes[5]]),
            an_count: u16::from_be_bytes([bytes[6], bytes[7]]),
            ns_count: u16::from_be_bytes([bytes[8], bytes[9]]),
            ar_count: u16::from_be_bytes([bytes[10], bytes[11]]),
        })
    }
}

#[derive(Debug, Clone)]
pub struct Question {
    domain: Domain,
    query_type: QueryType,
    query_class: QueryClass,
}

impl Question {
    fn as_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![];

        bytes.put_slice(&self.domain.as_bytes());
        bytes.put_slice(&(self.query_type as u16).to_be_bytes());
        bytes.put_slice(&(self.query_class as u16).to_be_bytes());

        bytes
    }
    fn try_from_bytes(bytes: &[u8], offset: usize) -> anyhow::Result<(Self, usize)> {
        let (domain, domain_bytes_read) = Domain::try_from_bytes(bytes, offset)?;
        let remaining_bytes = &bytes[offset + domain_bytes_read..];
        if remaining_bytes.len() < 4 {
            return Err(anyhow!("Not enough bytes for Question"));
        }
        Ok((
            Self {
                domain,
                query_type: QueryType::try_from_u16(u16::from_be_bytes([
                    remaining_bytes[0],
                    remaining_bytes[1],
                ]))?,
                query_class: QueryClass::try_fromu16(u16::from_be_bytes([
                    remaining_bytes[2],
                    remaining_bytes[3],
                ]))?,
            },
            domain_bytes_read + 4,
        ))
    }
}

#[derive(Debug, Clone)]
pub struct Answer {
    pub name: Domain,
    pub query_type: QueryType,
    pub query_class: QueryClass,
    pub time_to_live: u32,
    /// RDATA
    pub data: Vec<u8>,
}

impl Answer {
    fn as_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![];
        bytes.put_slice(&self.name.as_bytes());
        bytes.put_slice(&(self.query_type as u16).to_be_bytes());
        bytes.put_slice(&(self.query_class as u16).to_be_bytes());
        bytes.put_slice(&self.time_to_live.to_be_bytes());
        bytes.put_slice(&(self.data.len() as u16).to_be_bytes());
        bytes.put_slice(&self.data);
        bytes
    }

    pub fn from_question(question: &Question, data: Vec<u8>) -> Self {
        Self {
            name: question.domain.clone(),
            query_type: question.query_type,
            query_class: question.query_class,
            time_to_live: 60,
            data,
        }
    }

    fn try_from_bytes(bytes: &[u8], offset: usize) -> anyhow::Result<(Self, usize)> {
        let (domain, domain_bytes_read) = Domain::try_from_bytes(bytes, offset)?;
        let remaining_bytes = &bytes[offset + domain_bytes_read..];
        let query_type =
            QueryType::try_from_u16(u16::from_be_bytes([remaining_bytes[0], remaining_bytes[1]]))?;
        let query_class =
            QueryClass::try_fromu16(u16::from_be_bytes([remaining_bytes[2], remaining_bytes[3]]))?;
        let time_to_live = u32::from_be_bytes([
            remaining_bytes[4],
            remaining_bytes[5],
            remaining_bytes[6],
            remaining_bytes[7],
        ]);
        let data_len = u16::from_be_bytes([remaining_bytes[8], remaining_bytes[9]]);
        let data = remaining_bytes[10..10 + data_len as usize].to_vec();
        Ok((
            Self {
                name: domain,
                query_type,
                query_class,
                time_to_live,
                data,
            },
            10 + data_len as usize + domain_bytes_read,
        ))
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy)]
pub enum QueryType {
    A = 1,
    CNAME = 5,
}

impl QueryType {
    fn try_from_u16(value: u16) -> anyhow::Result<Self> {
        match value {
            1 => Ok(Self::A),
            5 => Ok(Self::CNAME),
            _ => Err(anyhow!("invalid value {value}")),
        }
    }
}

#[repr(u16)]
#[derive(Debug, Clone, Copy)]
pub enum QueryClass {
    /// The Internet
    IN = 1,
}

impl QueryClass {
    fn try_fromu16(value: u16) -> anyhow::Result<Self> {
        match value {
            1 => Ok(Self::IN),
            _ => Err(anyhow!("Unknown value for Class {value}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Domain {
    labels: Vec<String>,
}

impl Domain {
    const COMPRESSION_MASK: usize = 0b11 << 6;
    fn as_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![];

        for label in &self.labels {
            bytes.push(label.len() as u8);
            bytes.put_slice(label.as_bytes());
        }
        // Domain is terminatd by a null byte
        bytes.push(0);
        bytes
    }

    fn try_from_bytes(bytes: &[u8], offset: usize) -> anyhow::Result<(Self, usize)> {
        let mut labels = vec![];
        let idx = Self::labels_from_bytes(bytes, &mut labels, offset)?;
        Ok((Self { labels }, idx))
    }
    fn labels_from_bytes(
        bytes: &[u8],
        labels: &mut Vec<String>,
        offset: usize,
    ) -> anyhow::Result<usize> {
        let mut idx = offset;
        while bytes[idx] != 0 {
            let content_len = bytes[idx] as usize;
            idx += 1;
            if content_len & Self::COMPRESSION_MASK == Self::COMPRESSION_MASK {
                eprintln!("Compressed Domain {content_len:0x}");
                // clear compression mask, and grab the next 8bits
                let compressed_offset =
                    (content_len & !Self::COMPRESSION_MASK) + bytes[idx] as usize;
                let _read_bytes = Self::labels_from_bytes(bytes, labels, compressed_offset)?;
                return Ok(1 + idx - offset);
            }
            // dbg!(hex::encode(&bytes[idx..(idx + content_len)]));
            let label = str::from_utf8(&bytes[idx..(idx + content_len)])
                .expect("Invalid UTF-8 String")
                .to_owned();
            labels.push(label);
            idx += content_len;
            if idx >= bytes.len() {
                return Err(anyhow!("Unexpected bytes end"));
            }
        }
        Ok(idx + 1 - offset)
    }
    pub fn from_string(domain: &str) -> Self {
        let labels = domain
            .split(".")
            .map(|section| section.to_string())
            .collect();
        Domain { labels }
    }
}

#[cfg(test)]
mod domain_tests {
    use crate::dns::Domain;

    impl Domain {
        fn as_string(&self) -> String {
            self.labels.join(".")
        }
    }
    #[test]
    fn test_parse_domain() {
        let domain_bytes = hex::decode("06676f6f676c6503636f6d00").expect("Invalid hex string");
        let (parsed_domain, bytes_read) =
            Domain::try_from_bytes(&domain_bytes, 0).expect("Expected valid test");
        assert_eq!("google.com", parsed_domain.as_string());
        assert_eq!(12, bytes_read)
    }

    #[test]
    fn test_domain_to_bytes() {
        let domain_bytes = hex::decode("06676f6f676c6503636f6d00").expect("Invalid hex string");
        let (parsed_domain, bytes_read) =
            Domain::try_from_bytes(&domain_bytes, 0).expect("Expected valid test");
        assert_eq!("google.com", parsed_domain.as_string());
        assert_eq!(12, bytes_read);
        // Check if as_bytes is the same as original bytes
        assert_eq!(domain_bytes, parsed_domain.as_bytes());
    }

    #[test]
    fn test_compressed_domain() {
        let mut domain_bytes = hex::decode("06676f6f676c6503636f6d00").expect("Invalid hex string");
        let offset = domain_bytes.len();
        assert_eq!(0b11000000, Domain::COMPRESSION_MASK);
        domain_bytes.push(Domain::COMPRESSION_MASK as u8);
        domain_bytes.push(0);
        let (parsed_domain, bytes_read) =
            Domain::try_from_bytes(&domain_bytes, offset).expect("Expected valid test");
        assert_eq!("google.com", parsed_domain.as_string());
        // we read the two bytes of the pointer
        assert_eq!(2, bytes_read);
    }
}

#[cfg(test)]
mod message_test {
    use crate::dns::Message;

    #[test]
    fn test_compressed_domain() {
        let message_bytes =
            hex::decode("069c0100000200000000000003616263116c6f6e67617373646f6d61696e6e616d6503636f6d000001000103646566c01000010001")
                .expect("expected valid message bytes");
        let message = Message::try_from_bytes(&message_bytes);
        assert!(message.is_ok());
    }

    #[test]
    fn test_parse_answers() {
        let message_bytes = hex::decode("60e081000001000100000000046d61696c0672656464697403636f6d0000010001046d61696c0672656464697403636f6d000001000100000e1000049765418c").expect("expected valid message");
        let message = Message::try_from_bytes(&message_bytes);
        assert!(message.is_ok())
    }
}
