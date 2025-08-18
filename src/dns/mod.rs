#[derive(Debug)]
#[repr(C)]
pub struct Header {
    // header
    id: u16,
    //
    // 1 bit: Query Response Indicator (0: Query, 1: Response)
    // 4 bit: Operation Code, query message type
    // 1 bit: Authoritative Answer (1 if sever "owns" the domain queried)
    // 1 bit: Truncation (1 if message > 512 bytes, always 0 in UDP)
    // 1 bit: Recursion Desired
    // 1 bit: Recursion Available
    // 3 bit: DNSSEC query reserved
    // 4 bit: Response Code (Response Status)
    flags: u16,
    // Question count
    qd_count: u16,
    // Answer count
    an_count: u16,
    // Authority record count
    ns_count: u16,
    // Additional record count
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
    // Bit accessors
    pub fn set_qr(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 15;
        } else {
            self.flags &= !(1 << 15);
        }
    }

    pub fn set_opcode(&mut self, opcode: u8) {
        self.flags &= !(0b1111 << 11); // Clear bits 11–14
        self.flags |= ((opcode & 0b1111) as u16) << 11;
    }

    pub fn set_aa(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 10;
        } else {
            self.flags &= !(1 << 10);
        }
    }

    pub fn set_tc(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 9;
        } else {
            self.flags &= !(1 << 9);
        }
    }

    pub fn set_rd(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 8;
        } else {
            self.flags &= !(1 << 8);
        }
    }

    pub fn set_ra(&mut self, value: bool) {
        if value {
            self.flags |= 1 << 7;
        } else {
            self.flags &= !(1 << 7);
        }
    }

    pub fn set_rcode(&mut self, value: u8) {
        self.flags &= !0b1111; // Clear lowest 4 bits
        self.flags |= (value & 0b1111) as u16;
    }

    pub fn as_bytes(&self) -> [u8; 12] {
        debug_assert_eq!(std::mem::size_of::<Self>(), 12);

        let mut buf = [0u8; 12];

        buf[0..2].copy_from_slice(&self.id.to_be_bytes());
        buf[2..4].copy_from_slice(&self.flags.to_be_bytes());
        buf[4..6].copy_from_slice(&self.qd_count.to_be_bytes());
        buf[6..8].copy_from_slice(&self.an_count.to_be_bytes());
        buf[8..10].copy_from_slice(&self.ns_count.to_be_bytes());
        buf[10..12].copy_from_slice(&self.ar_count.to_be_bytes());

        buf
    }
}
