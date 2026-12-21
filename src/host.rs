// Host import wrapper (from Dreamport template concept). A reader uses this to read the opened container.
#[link(wasm_import_module = "dp_host")]
extern "C" {
    fn read(offset: i64, dst_ptr: i32, len: i32) -> i32;
}

pub struct Container {
    pub len: i64,
}

impl Container {
    pub fn new(len: i64) -> Self {
        Self { len }
    }

    pub fn read(&self, offset: i64, dst: &mut [u8]) -> Result<(), i32> {
        if offset < 0 || offset as u64 > self.len as u64 { return Err(-5); }
        let end = offset as u64 + dst.len() as u64;
        if end > self.len as u64 { return Err(-5); }
        let mut done = 0usize;
        while done < dst.len() {
            let n = unsafe { read(offset + done as i64, dst.as_mut_ptr().add(done) as i32, (dst.len() - done) as i32) };
            if n < 0 { return Err(n); }
            if n == 0 { return Err(-5); }
            done += n as usize;
        }
        Ok(())
    }
}
