//! Boneworks Unity assets Dreamport module (skeleton, ABI v4).
//! See https://github.com/SomniumSpace/dreamport

pub mod host;

use std::alloc::{alloc, dealloc, Layout};
use std::string::String;
use std::vec::Vec;
use host::Container;

const ABI_VERSION: u32 = 4;
const ALIGN: usize = 16;
const CORRUPT: i64 = -1;
const UNSUPPORTED: i64 = -2;
const TOO_LARGE: i64 = -3;
const BAD_ARGUMENTS: i64 = -5;

static mut LAST_OUTPUT: Vec<u8> = Vec::new();

#[no_mangle]
pub extern "C" fn dp_abi() -> u32 { ABI_VERSION }

#[no_mangle]
pub extern "C" fn dp_alloc(len: u32) -> u32 {
    if len == 0 { return 0; }
    match Layout::from_size_align(len as usize, ALIGN) {
        Ok(layout) => unsafe { alloc(layout) as usize as u32 },
        Err(_) => 0,
    }
}

#[no_mangle]
pub extern "C" fn dp_free(ptr: u32, len: u32) {
    if ptr == 0 || len == 0 { return; }
    if let Ok(layout) = Layout::from_size_align(len as usize, ALIGN) {
        unsafe { dealloc(ptr as usize as *mut u8, layout) }
    }
}

const DESCRIPTION: &[u8] = br#"{"readers":["boneworks-unity-assets"],"decoders":["unity-mesh-meta-v1","unity-asset-info-v1","unity-mesh-v1","unity-texture-meta-v1","unity-material-meta-v1","unity-transform-v1","unity-meshfilter-v1","unity-gameobject-meta-v1","unity-gameobject-v1","unity-meshrenderer-meta-v1","unity-meshrenderer-v1","unity-texture2d-v1","unity-material-v1","unity-texture-rgba-v1"]}"#;

#[no_mangle]
pub extern "C" fn dp_describe() -> i64 {
    unsafe {
        LAST_OUTPUT.clear();
        LAST_OUTPUT.extend_from_slice(DESCRIPTION);
        LAST_OUTPUT.len() as i64
    }
}

#[no_mangle]
pub extern "C" fn dp_output() -> u32 {
    unsafe { LAST_OUTPUT.as_ptr() as usize as u32 }
}

fn write_u32_le(out: &mut [u8], off: usize, v: u32) {
    if off + 4 > out.len() { return; }
    out[off] = (v & 0xff) as u8;
    out[off+1] = ((v >> 8) & 0xff) as u8;
    out[off+2] = ((v >> 16) & 0xff) as u8;
    out[off+3] = ((v >> 24) & 0xff) as u8;
}
fn write_i32_le(out: &mut [u8], off: usize, v: i32) { write_u32_le(out, off, v as u32); }

fn decode_unity_mesh_meta_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UMM1");
    let _le = true; // BONEWORKS prototype assumes LE payload
    if input.len() < 32 { return CORRUPT; }

    let mut p: usize = 0;
    let name_len = read_i32_le(input, p).unwrap_or(-1);
    if name_len < 0 || name_len > 1024 { return CORRUPT; }
    p += 4 + (name_len as usize);
    let rem = p % 4; if rem != 0 { p += 4 - rem; }
    if p + 4 > input.len() { return CORRUPT; }
    let submesh_count = read_i32_le(input, p).unwrap_or(-1); p += 4;
    if submesh_count < 0 || submesh_count > 4096 { return CORRUPT; }

    let mut total_index_count: u32 = 0;
    let mut total_vertex_count: u32 = 0;
    for _ in 0..submesh_count {
        if p + 48 > input.len() { return CORRUPT; }
        let _first_byte = read_u32_le(input, p).unwrap_or(0); p += 4;
        let index_count = read_u32_le(input, p).unwrap_or(0); p += 4;
        let _topology = read_i32_le(input, p).unwrap_or(0); p += 4;
        let _base_vertex = read_u32_le(input, p).unwrap_or(0); p += 4;
        let first_vertex = read_u32_le(input, p).unwrap_or(0); p += 4;
        let vertex_count = read_u32_le(input, p).unwrap_or(0); p += 4;
        p += 24; // localAABB
        total_index_count = total_index_count.saturating_add(index_count);
        let end_v = first_vertex.saturating_add(vertex_count);
        if end_v > total_vertex_count { total_vertex_count = end_v; }
    }

    let expected16 = (total_index_count as usize).saturating_mul(2);
    let mut index_format: i32 = -1;
    let mut index_buffer_len: u32 = 0;
    let mut scan = p;
    while scan + 12 <= input.len() {
        if input[scan] == 0 && input[scan+1] <= 1 && input[scan+2] <= 1 && input[scan+3] <= 1 {
            let fmt = read_i32_le(input, scan+4).unwrap_or(-1);
            let lenb = read_i32_le(input, scan+8).unwrap_or(-1);
            if (fmt == 0 && (lenb as usize) == expected16) || (fmt == 1 && (lenb as usize) == expected16 * 2) {
                index_format = fmt;
                index_buffer_len = lenb as u32;
                break;
            }
        }
        scan += 1;
    }

    write_u32_le(output, 4, 1);
    write_u32_le(output, 8, total_vertex_count);
    write_u32_le(output, 12, total_index_count);
    write_i32_le(output, 16, index_format);
    write_i32_le(output, 20, submesh_count);
    write_u32_le(output, 24, index_buffer_len);
    write_u32_le(output, 28, name_len as u32);
    output.len() as i64
}

// Generic info decoder for any Unity object payload: returns fixed 64-byte struct.
// Layout: magic(4)="UAI1" ver(u32)=1 payloadLen(u32) nameLen(u32) nameHash(u32) reserved...
fn decode_unity_asset_info_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UAI1");
    write_u32_le(output, 4, 1);
    write_u32_le(output, 8, input.len() as u32);

    let name_len = read_i32_le(input, 0).unwrap_or(-1);
    if name_len >= 0 && name_len <= 1024 && (4 + (name_len as usize)) <= input.len() {
        write_u32_le(output, 12, name_len as u32);
        let mut hash: u32 = 2166136261;
        let bytes = &input[4..4 + (name_len as usize)];
        let mut i = 0usize;
        while i < bytes.len() {
            hash ^= bytes[i] as u32;
            hash = hash.wrapping_mul(16777619);
            i += 1;
        }
        write_u32_le(output, 16, hash);
    } else {
        write_i32_le(output, 12, -1);
    }
    output.len() as i64
}

fn find_ascii(input: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > input.len() { return None; }
    let mut i = 0usize;
    while i + needle.len() <= input.len() {
        if &input[i..i+needle.len()] == needle { return Some(i); }
        i += 1;
    }
    None
}

fn read_name_len(input: &[u8]) -> i32 {
    let n = read_i32_le(input, 0).unwrap_or(-1);
    if n < 0 || n > 1024 || (4 + (n as usize)) > input.len() { return -1; }
    n
}

// UTX1 v1 texture meta (64 bytes)
// magic "UTX1", ver u32, payloadLen u32, nameLen i32, nameHash u32, hasResS u32, resSStringOffset u32, reserved...
fn decode_unity_texture_meta_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UTX1");
    write_u32_le(output, 4, 1);
    write_u32_le(output, 8, input.len() as u32);
    let name_len = read_name_len(input);
    write_i32_le(output, 12, name_len);
    if name_len >= 0 {
        let mut hash: u32 = 2166136261;
        let bytes = &input[4..4 + (name_len as usize)];
        let mut i = 0usize;
        while i < bytes.len() { hash ^= bytes[i] as u32; hash = hash.wrapping_mul(16777619); i += 1; }
        write_u32_le(output, 16, hash);
    }
    if let Some(pos) = find_ascii(input, b".resS") {
        write_u32_le(output, 20, 1);
        write_u32_le(output, 24, pos as u32);
    }
    output.len() as i64
}

// UMA1 v1 material meta (64 bytes)
fn read_name_at(input: &[u8], off: usize) -> (i32, u32) {
    let n = read_i32_le(input, off).unwrap_or(-1);
    if n < 0 || n > 4096 || (off + 4 + (n as usize)) > input.len() { return (-1, 0); }
    let mut hash: u32 = 2166136261;
    let bytes = &input[off+4..off+4+(n as usize)];
    let mut i=0usize; while i<bytes.len(){ hash ^= bytes[i] as u32; hash = hash.wrapping_mul(16777619); i+=1; }
    (n, hash)
}

fn find_streamdata(input: &[u8]) -> (u64,u32,String) {
    // Find length-prefixed string ending with .resS/.resource
    let mut i: usize = 0;
    while i + 4 <= input.len() {
        let n = read_i32_le(input, i).unwrap_or(-1);
        if n > 4 && n < 260 {
            let s0 = i + 4;
            let s1 = s0 + (n as usize);
            if s1 <= input.len() {
                if let Ok(s) = core::str::from_utf8(&input[s0..s1]) {
                    if s.ends_with(".resS") || s.ends_with(".resource") {
                        // preceding fields are usually size(u32) and offset(u64) (or offset u32/u64 depending)
                        if i >= 12 {
                            let size = read_u32_le(input, i-4).unwrap_or(0);
                            let off64 = read_u64_le(input, i-12).unwrap_or(0);
                            return (off64, size, s.to_string());
                        }
                    }
                }
            }
        }
        i += 1;
    }
    (0,0,String::new())
}
fn read_u64_le(buf:&[u8], off:usize)->Option<u64>{
    let lo = read_u32_le(buf,off)? as u64;
    let hi = read_u32_le(buf,off+4)? as u64;
    Some((hi<<32)|lo)
}
fn write_u64_le(out:&mut [u8], off:usize, v:u64){
    write_u32_le(out,off,(v & 0xffff_ffff) as u32);
    write_u32_le(out,off+4,((v>>32)&0xffff_ffff) as u32);
}

// UTX2 (128 bytes) Texture2D v1 best-effort
// magic,ver,nameLen,nameHash,width,height,format,mipCount,streamOffset(u64),streamSize(u32),streamPathLen(u32),streamPathHash(u32)
fn decode_unity_texture2d_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 128 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b=0; }
    output[0..4].copy_from_slice(b"UTX2"); write_u32_le(output,4,1);
    let name_len = read_name_len(input);
    write_i32_le(output,8,name_len);
    if name_len >= 0 {
        let (n,h)=read_name_at(input,0); write_u32_le(output,12,n as u32); write_u32_le(output,16,h);
    }
    // heuristic width/height/format after name
    let mut p = 4 + if name_len>0 { name_len as usize } else {0};
    let rem = p % 4; if rem != 0 { p += 4-rem; }
    // scan a small window for plausible width/height/format/mipCount
    let mut w=0i32; let mut h=0i32; let mut fmt= -1i32; let mut mips=0i32;
    let mut q=p;
    while q + 20 <= input.len() && q < p + 128 {
        let a=read_i32_le(input,q).unwrap_or(-1);
        let b=read_i32_le(input,q+4).unwrap_or(-1);
        let c=read_i32_le(input,q+8).unwrap_or(-1);
        // common: width,height,completeImageSize,textureFormat,mipCount
        let d=read_i32_le(input,q+12).unwrap_or(-1);
        let e=read_i32_le(input,q+16).unwrap_or(-1);
        if a>0 && a<=16384 && b>0 && b<=16384 && d>=0 && d<5000 && e>0 && e<=32 {
            w=a; h=b; fmt=d; mips=e; break;
        }
        // alternate: width,height,textureFormat,mipCount
        if a>0 && a<=16384 && b>0 && b<=16384 && c>=0 && c<5000 && d>0 && d<=32 {
            w=a; h=b; fmt=c; mips=d; break;
        }
        q+=4;
    }
    write_i32_le(output,20,w); write_i32_le(output,24,h); write_i32_le(output,28,fmt); write_i32_le(output,32,mips);
    let (soff, ssize, spath) = find_streamdata(input);
    write_u64_le(output,40,soff); write_u32_le(output,48,ssize);
    write_u32_le(output,52,spath.len() as u32);
    // path hash
    let mut sh:u32=2166136261; for bb in spath.as_bytes(){ sh ^= *bb as u32; sh = sh.wrapping_mul(16777619); }
    write_u32_le(output,56,sh);
    // copy path bytes at 64
    let maxp = 128-64;
    let ncopy = core::cmp::min(maxp, spath.len());
    if ncopy>0 { output[64..64+ncopy].copy_from_slice(&spath.as_bytes()[..ncopy]); }
    128
}

// UMA2 (128 bytes) Material v1 best-effort
fn decode_unity_material_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 128 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b=0; }
    output[0..4].copy_from_slice(b"UMA2"); write_u32_le(output,4,1);
    let name_len = read_name_len(input);
    write_i32_le(output,8,name_len);
    if name_len >= 0 { let (n,h)=read_name_at(input,0); write_u32_le(output,12,n as u32); write_u32_le(output,16,h); }
    // TexEnv key scan: keys in priority order; reject matches inside longer identifiers
    // (e.g. "_MainTex_ST"); PPtr must sit exactly after the aligned key string.
    let keys: [&[u8]; 5] = [b"_MainTex", b"_BaseMap", b"_AlbedoMap", b"_Albedo", b"_Diffuse"];
    let mut found = false;
    for key in keys.iter() {
        if found { break; }
        let mut i: usize = 0;
        while i + key.len() <= input.len() {
            if &input[i..i+key.len()] == *key {
                let after = i + key.len();
                let mut accept = true;
                if after < input.len() {
                    let nb = input[after];
                    if key.len() % 4 != 0 { if nb != 0 { accept = false; } }
                    else if nb > 64 { accept = false; }
                }
                if accept {
                    let cand = (after + 3) & !3usize;
                    if cand + 12 <= input.len() {
                        if let Some((fid,pid)) = read_pptr(input, cand) {
                            if fid >= 0 && fid <= 64 && pid > 0 {
                                write_i32_le(output,20,fid); write_i64_le(output,24,pid); found = true; break;
                            }
                        }
                    }
                }
            }
            i += 1;
        }
    }
    128
}


fn dec565(c:u16)->(u8,u8,u8){
    let mut r=((c>>11)&0x1f) as u8; r=(r<<3)|(r>>2);
    let mut g=((c>>5)&0x3f) as u8; g=(g<<2)|(g>>4);
    let mut b=(c&0x1f) as u8; b=(b<<3)|(b>>2);
    (r,g,b)
}

// Input: header 20 bytes: magic UTR2 ver width height format, then raw texture bytes.
// Output: RGBA8 pixels width*height*4
fn decode_unity_texture_rgba_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if input.len() < 20 { return CORRUPT; }
    if &input[0..4] != b"UTR2" { return BAD_ARGUMENTS; }
    let width = read_u32_le(input,8).unwrap_or(0) as usize;
    let height = read_u32_le(input,12).unwrap_or(0) as usize;
    let format = read_u32_le(input,16).unwrap_or(0) as i32;
    if width==0 || height==0 || width>8192 || height>8192 { return BAD_ARGUMENTS; }
    let need = width*height*4;
    if output.len() != need { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b=0; }
    let src=&input[20..];
    if format == 4 { // RGBA32
        let n=core::cmp::min(need, src.len()); output[..n].copy_from_slice(&src[..n]); return need as i64;
    }
    if format == 10 { // DXT1
        let blocks_x=(width+3)/4; let blocks_y=(height+3)/4; let mut p=0usize;
        for by in 0..blocks_y { for bx in 0..blocks_x {
            if p+8>src.len() { return need as i64; }
            let c0 = (src[p] as u16) | ((src[p+1] as u16)<<8);
            let c1 = (src[p+2] as u16) | ((src[p+3] as u16)<<8);
            let codes = (src[p+4] as u32) | ((src[p+5] as u32)<<8) | ((src[p+6] as u32)<<16) | ((src[p+7] as u32)<<24); p+=8;
            let (r0,g0,b0)=dec565(c0); let (r1,g1,b1)=dec565(c1);
            for py in 0..4 { for px in 0..4 {
                let idx=((codes>>(2*(4*py+px)))&3) as u8;
                let (r,g,b,a)= if c0>c1 { match idx {0=>(r0,g0,b0,255),1=>(r1,g1,b1,255),2=>(((2*r0 as u16 + r1 as u16)/3) as u8,((2*g0 as u16+g1 as u16)/3) as u8,((2*b0 as u16+b1 as u16)/3) as u8,255),_=>(((r0 as u16 + 2*r1 as u16)/3) as u8,((g0 as u16+2*g1 as u16)/3) as u8,((b0 as u16+2*b1 as u16)/3) as u8,255)} } else { match idx {0=>(r0,g0,b0,255),1=>(r1,g1,b1,255),2=>(((r0 as u16+r1 as u16)/2) as u8,((g0 as u16+g1 as u16)/2) as u8,((b0 as u16+b1 as u16)/2) as u8,255),_=>(0,0,0,0)} };
                let x=bx*4+px; let y=by*4+py; if x<width && y<height { let o=(y*width+x)*4; output[o]=r; output[o+1]=g; output[o+2]=b; output[o+3]=a; }
            }}
        }}
        return need as i64;
    }
    if format == 12 { // DXT5
        let blocks_x=(width+3)/4; let blocks_y=(height+3)/4; let mut p=0usize;
        for by in 0..blocks_y { for bx in 0..blocks_x {
            if p+16>src.len() { return need as i64; }
            let a0=src[p]; let a1=src[p+1];
            let mut acodes:u64=0; let mut i=0usize; while i<6 { acodes |= (src[p+2+i] as u64) << (8*i); i+=1; }
            let mut alphas=[0u8;8]; alphas[0]=a0; alphas[1]=a1;
            if a0>a1 { let mut i=2usize; while i<8 { alphas[i]=(((6-(i as i32-1))*(a0 as i32) + ((i as i32-1))*(a1 as i32))/7) as u8; i+=1; } }
            else { let mut i=2usize; while i<6 { alphas[i]=(((4-(i as i32-1))*(a0 as i32) + ((i as i32-1))*(a1 as i32))/5) as u8; i+=1; } alphas[6]=0; alphas[7]=255; }
            p+=8;
            let c0 = (src[p] as u16) | ((src[p+1] as u16)<<8);
            let c1 = (src[p+2] as u16) | ((src[p+3] as u16)<<8);
            let codes = (src[p+4] as u32) | ((src[p+5] as u32)<<8) | ((src[p+6] as u32)<<16) | ((src[p+7] as u32)<<24); p+=8;
            let (r0,g0,b0)=dec565(c0); let (r1,g1,b1)=dec565(c1);
            for py in 0..4 { for px in 0..4 {
                let pix=4*py+px;
                let aidx=((acodes>>(3*pix))&7) as usize;
                let idx=((codes>>(2*pix))&3) as u8;
                let (r,g,b)= match idx {0=>(r0,g0,b0),1=>(r1,g1,b1),2=>(((2*r0 as u16 + r1 as u16)/3) as u8,((2*g0 as u16+g1 as u16)/3) as u8,((2*b0 as u16+b1 as u16)/3) as u8),_=>(((r0 as u16 + 2*r1 as u16)/3) as u8,((g0 as u16+2*g1 as u16)/3) as u8,((b0 as u16+2*b1 as u16)/3) as u8)};
                let x=bx*4+px; let y=by*4+py; if x<width && y<height { let o=(y*width+x)*4; output[o]=r; output[o+1]=g; output[o+2]=b; output[o+3]=alphas[aidx]; }
            }}
        }}
        return need as i64;
    }
    UNSUPPORTED
}
// UGM1 (64 bytes): gameobject meta
fn decode_unity_gameobject_meta_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UGM1"); write_u32_le(output,4,1);
    if input.len() < 8 { return CORRUPT; }
    let comp_count = read_i32_le(input,0).unwrap_or(-1);
    if comp_count < 0 || comp_count > 256 { return CORRUPT; }
    let mut p = 4usize + (comp_count as usize)*12;
    if p + 4 > input.len() { return CORRUPT; }
    let _layer = read_i32_le(input,p).unwrap_or(0); p+=4;
    if p + 4 > input.len() { return CORRUPT; }
    let (name_len, name_hash) = read_name_at(input,p);
    write_u32_le(output,8, comp_count as u32);
    write_i32_le(output,12, name_len);
    write_u32_le(output,16, name_hash);
    64
}

// UGO1 variable: 32-byte header + compCount*12 + nameLen bytes
// header: magic,ver,compCount,nameLen,nameHash,componentsOffset,nameOffset,reserved
fn decode_unity_gameobject_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if input.len() < 8 { return CORRUPT; }
    let comp_count = read_i32_le(input,0).unwrap_or(-1);
    if comp_count < 0 || comp_count > 256 { return CORRUPT; }
    let mut p = 4usize + (comp_count as usize)*12;
    if p + 4 > input.len() { return CORRUPT; }
    let _layer = read_i32_le(input,p).unwrap_or(0); p+=4;
    let (name_len, name_hash) = read_name_at(input,p);
    let nlen = if name_len < 0 { 0 } else { name_len as usize };
    let comps_off = 32usize;
    let comps_bytes = (comp_count as usize) * 12;
    let name_off = comps_off + comps_bytes;
    let total = name_off + nlen;
    if output.len() != total { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UGO1"); write_u32_le(output,4,1);
    write_u32_le(output,8, comp_count as u32);
    write_u32_le(output,12, nlen as u32);
    write_u32_le(output,16, name_hash);
    write_u32_le(output,20, comps_off as u32);
    write_u32_le(output,24, name_off as u32);
    // components
    let mut c = 0usize;
    while c < (comp_count as usize) {
        let src = 4 + c*12;
        let dst = comps_off + c*12;
        if src+12 <= input.len() && dst+12 <= output.len() {
            let (fid,pid)=read_pptr(input,src).unwrap_or((0,0));
            write_i32_le(output,dst,fid);
            write_i64_le(output,dst+4,pid);
        }
        c+=1;
    }
    if nlen > 0 {
        let name_src = p + 4;
        if name_src + nlen <= input.len() {
            output[name_off..name_off+nlen].copy_from_slice(&input[name_src..name_src+nlen]);
        }
    }
    total as i64
}

fn looks_like_pptr_array(input: &[u8], off: usize) -> Option<i32> {
    let n = read_i32_le(input, off)?;
    if n < 0 || n > 32 { return None; }
    let need = off + 4 + (n as usize) * 12;
    if need > input.len() { return None; }
    let mut i = 0usize;
    while i < (n as usize) {
        let p = off + 4 + i*12;
        let (fid, pid) = read_pptr(input, p)?;
        if fid < 0 || fid > 64 { return None; }
        // pathId can be 0 for null pptr, else usually positive
        if pid < 0 { return None; }
        i += 1;
    }
    Some(n)
}

fn find_materials_pptr_array(input: &[u8]) -> (usize, i32) {
    // Exact v17 layout (proven by probe): m_Materials count at +64, then PPtr entries.
    if input.len() >= 68 {
        if let Some(cnt) = read_i32_le(input, 64) {
            if cnt >= 0 && cnt <= 4096 && 68 + (cnt as usize) * 12 <= input.len() {
                let mut ok = true;
                let mut i = 0i32;
                while i < cnt {
                    match read_pptr(input, 68 + (i as usize) * 12) {
                        Some((fid, pid)) => { if fid < 0 || fid > 64 || pid < 0 { ok = false; break; } }
                        None => { ok = false; break; }
                    }
                    i += 1;
                }
                if ok { return (64, cnt); }
            }
        }
    }
    // Fallback heuristic scan (tightened validation in looks_like_pptr_array)
    let mut off: usize = 16;
    while off + 4 <= input.len() {
        if let Some(n) = looks_like_pptr_array(input, off) {
            // avoid tiny false positives too early unless n>0; prefer arrays with n<=8
            if n >= 0 && n <= 16 {
                return (off, n);
            }
        }
        off += 4;
    }
    (0, 0)
}

// URM1 (64 bytes): meshrenderer meta
fn decode_unity_meshrenderer_meta_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"URM1"); write_u32_le(output,4,1);
    if input.len() < 12 { return CORRUPT; }
    let (go_f,go_p)=read_pptr(input,0).unwrap_or((0,0));
    let (_mats_off, mat_count) = find_materials_pptr_array(input);
    write_i32_le(output,8,go_f); write_i64_le(output,12,go_p);
    write_u32_le(output,20, if mat_count < 0 {0} else {mat_count as u32});
    64
}

// UMRD variable: 32-byte header + matCount*12 bytes
// header: magic,ver,goFileId,goPathId,matCount,matsOffset,reserved...
fn decode_unity_meshrenderer_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if input.len() < 12 { return CORRUPT; }
    let (go_f,go_p)=read_pptr(input,0).unwrap_or((0,0));
    let (mats_off_in, mat_count) = find_materials_pptr_array(input);
    let mat_count = if mat_count < 0 { 0 } else { mat_count as usize };
    let header = 32usize;
    let mats_bytes = mat_count * 12;
    let total = header + mats_bytes;
    if output.len() != total { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UMRD"); write_u32_le(output,4,1);
    write_i32_le(output,8,go_f); write_i64_le(output,12,go_p);
    write_u32_le(output,20, mat_count as u32);
    write_u32_le(output,24, header as u32);
    let mut i=0usize;
    while i < mat_count {
        let src = mats_off_in + 4 + i*12;
        let dst = header + i*12;
        if src+12 <= input.len() {
            let (fid,pid)=read_pptr(input,src).unwrap_or((0,0));
            write_i32_le(output,dst,fid);
            write_i64_le(output,dst+4,pid);
        }
        i+=1;
    }
    total as i64
}

// UTR1 v1 (96 bytes)
// magic "UTR1"(4) ver u32
// gameObject fileId i32 pathId i64
// localRotation x,y,z,w f32
// localPosition x,y,z f32
// localScale x,y,z f32
// father fileId i32 pathId i64
// childCount u32
fn decode_unity_transform_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 96 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UTR1");
    write_u32_le(output, 4, 1);
    if input.len() < 56 { return CORRUPT; }
    let mut p: usize = 0;
    let (go_f, go_p) = match read_pptr(input, p) { Some(v)=>v, None=>return CORRUPT }; p += 12;
    // rotation xyzw, position xyz, scale xyz (floats)
    if p + 40 > input.len() { return CORRUPT; }
    let rx = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let ry = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let rz = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let rw = read_f32_le(input,p).unwrap_or(1.0); p+=4;
    let px = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let py = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let pz = read_f32_le(input,p).unwrap_or(0.0); p+=4;
    let sx = read_f32_le(input,p).unwrap_or(1.0); p+=4;
    let sy = read_f32_le(input,p).unwrap_or(1.0); p+=4;
    let sz = read_f32_le(input,p).unwrap_or(1.0); p+=4;

    let child_count = read_i32_le(input, p).unwrap_or(-1); p+=4;
    if child_count < 0 || child_count > 100000 { return CORRUPT; }
    let skip = (child_count as usize).saturating_mul(12);
    if p + skip > input.len() { return CORRUPT; }
    p += skip;
    let (fa_f, fa_p) = if p + 12 <= input.len() { read_pptr(input,p).unwrap_or((0,0)) } else { (0,0) };

    write_i32_le(output, 8, go_f); write_i64_le(output, 12, go_p);
    write_f32_le(output, 20, rx); write_f32_le(output, 24, ry); write_f32_le(output, 28, rz); write_f32_le(output, 32, rw);
    write_f32_le(output, 36, px); write_f32_le(output, 40, py); write_f32_le(output, 44, pz);
    write_f32_le(output, 48, sx); write_f32_le(output, 52, sy); write_f32_le(output, 56, sz);
    write_i32_le(output, 60, fa_f); write_i64_le(output, 64, fa_p);
    write_u32_le(output, 72, child_count as u32);
    96
}

// UMF1 v1 (48 bytes)
// magic "UMF1" ver u32, gameObject pptr, mesh pptr
fn decode_unity_meshfilter_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 48 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UMF1");
    write_u32_le(output, 4, 1);
    if input.len() < 24 { return CORRUPT; }
    let (go_f, go_p) = match read_pptr(input,0) { Some(v)=>v, None=>return CORRUPT };
    let (me_f, me_p) = match read_pptr(input,12) { Some(v)=>v, None=>return CORRUPT };
    write_i32_le(output, 8, go_f); write_i64_le(output, 12, go_p);
    write_i32_le(output, 20, me_f); write_i64_le(output, 24, me_p);
    48
}

fn decode_unity_material_meta_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UMA1");
    write_u32_le(output, 4, 1);
    write_u32_le(output, 8, input.len() as u32);
    let name_len = read_name_len(input);
    write_i32_le(output, 12, name_len);
    if name_len >= 0 {
        let mut hash: u32 = 2166136261;
        let bytes = &input[4..4 + (name_len as usize)];
        let mut i = 0usize;
        while i < bytes.len() { hash ^= bytes[i] as u32; hash = hash.wrapping_mul(16777619); i += 1; }
        write_u32_le(output, 16, hash);
    }
    output.len() as i64
}

// UMSH v1 binary layout (little-endian)
// 0x00 magic "UMSH"
// 0x04 version u32 = 1
// 0x08 vertexCount u32
// 0x0C indexCount u32
// 0x10 indexFormat u32 (0=u16,1=u32)
// 0x14 vertexStride u32 (bytes in source stream)
// 0x18 positionsOffset u32 (float32 xyz)
// 0x1C positionsBytes u32
// 0x20 normalsOffset u32 (float32 xyz)
// 0x24 normalsBytes u32
// 0x28 uvsOffset u32 (float32 uv)
// 0x2C uvsBytes u32
// 0x30 indicesOffset u32
// 0x34 indicesBytes u32
// 0x38 subMeshCount u32
// 0x3C reserved u32
// data follows at offsets
fn decode_unity_mesh_v1(input: &[u8], output: &mut [u8]) -> i64 {
    if output.len() < 64 { return BAD_ARGUMENTS; }
    for b in output.iter_mut() { *b = 0; }
    output[0..4].copy_from_slice(b"UMSH");
    write_u32_le(output, 4, 1);

    if input.len() < 32 { return CORRUPT; }
    let mut p: usize = 0;
    let name_len = read_i32_le(input, p).unwrap_or(-1);
    if name_len < 0 || name_len > 1024 { return CORRUPT; }
    p += 4 + (name_len as usize);
    let rem = p % 4; if rem != 0 { p += 4 - rem; }
    if p + 4 > input.len() { return CORRUPT; }
    let submesh_count = read_i32_le(input, p).unwrap_or(-1); p += 4;
    if submesh_count < 0 || submesh_count > 4096 { return CORRUPT; }

    let mut total_index_count: u32 = 0;
    for _ in 0..submesh_count {
        if p + 48 > input.len() { return CORRUPT; }
        p += 4; // firstByte
        let index_count = read_u32_le(input, p).unwrap_or(0); p += 4;
        p += 4; // topology
        p += 4; // baseVertex
        p += 4; // firstVertex
        p += 4; // vertexCount
        p += 24; // localAABB
        total_index_count = total_index_count.saturating_add(index_count);
    }

    let expected16 = (total_index_count as usize).saturating_mul(2);
    let mut index_format: i32 = -1;
    let mut index_buffer_pos: usize = 0;
    let mut index_buffer_len: usize = 0;
    let mut scan = p;
    while scan + 12 <= input.len() {
        if input[scan] == 0 && input[scan+1] <= 1 && input[scan+2] <= 1 && input[scan+3] <= 1 {
            let fmt = read_i32_le(input, scan+4).unwrap_or(-1);
            let lenb = read_i32_le(input, scan+8).unwrap_or(-1);
            if (fmt == 0 && (lenb as usize) == expected16) || (fmt == 1 && (lenb as usize) == expected16 * 2) {
                index_format = fmt;
                index_buffer_pos = scan + 12;
                index_buffer_len = lenb as usize;
                break;
            }
        }
        scan += 1;
    }
    if index_format < 0 || index_buffer_pos + index_buffer_len > input.len() { return CORRUPT; }

    let mut after_index = index_buffer_pos + index_buffer_len;
    let rem2 = after_index % 4; if rem2 != 0 { after_index += 4 - rem2; }
    if after_index + 8 > input.len() { return CORRUPT; }

    let vertex_count = read_i32_le(input, after_index).unwrap_or(-1); after_index += 4;
    let channel_count = read_i32_le(input, after_index).unwrap_or(-1); after_index += 4;
    if vertex_count <= 0 || vertex_count > 2_000_000 || channel_count < 0 || channel_count > 32 { return CORRUPT; }

    let mut ch_stream = [0u8; 32];
    let mut ch_offset = [0u8; 32];
    let mut ch_format = [0u8; 32];
    let mut ch_dim = [0u8; 32];
    let mut cidx = 0usize;
    while cidx < (channel_count as usize) {
        if after_index + 4 > input.len() { return CORRUPT; }
        if cidx < 32 {
            ch_stream[cidx] = input[after_index];
            ch_offset[cidx] = input[after_index+1];
            ch_format[cidx] = input[after_index+2];
            ch_dim[cidx] = input[after_index+3];
        }
        after_index += 4;
        cidx += 1;
    }
    if after_index + 4 > input.len() { return CORRUPT; }
    let data_size = read_i32_le(input, after_index).unwrap_or(-1); after_index += 4;
    if data_size <= 0 { return CORRUPT; }
    let data_size_us = data_size as usize;
    if after_index + data_size_us > input.len() { return CORRUPT; }

    let mut stride: usize = 0;
    let mut ci = 0usize;
    while ci < (channel_count as usize) && ci < 32 {
        if ch_dim[ci] > 0 {
            let fmt_size = match ch_format[ci] { 0=>4,1=>2,2=>1,3=>1,4=>2,5=>2,6=>1,7=>1,8=>2,9=>2,10=>4,11=>4,_=>4 };
            let end_off = (ch_offset[ci] as usize) + fmt_size * (ch_dim[ci] as usize);
            if end_off > stride { stride = end_off; }
        }
        ci += 1;
    }
    if stride == 0 { return CORRUPT; }
    if (vertex_count as usize) * stride > data_size_us {
        let inferred = data_size_us / (vertex_count as usize);
        if inferred == 0 { return CORRUPT; }
        stride = inferred;
    }

    let vc = vertex_count as usize;
    let ic = total_index_count as usize;
    let pos_bytes = vc * 12;
    let nrm_bytes = vc * 12;
    let uv_bytes = vc * 8;
    let idx_bytes = if index_format == 0 { ic * 2 } else { ic * 4 };

    let header_size: usize = 64;
    let pos_off = header_size;
    let nrm_off = pos_off + pos_bytes;
    let uv_off = nrm_off + nrm_bytes;
    let idx_off = uv_off + uv_bytes;
    let total = idx_off + idx_bytes;
    if output.len() != total { return BAD_ARGUMENTS; } // caller must provide exact size

    // header
    write_u32_le(output, 8, vc as u32);
    write_u32_le(output, 12, ic as u32);
    write_u32_le(output, 16, index_format as u32);
    write_u32_le(output, 20, stride as u32);
    write_u32_le(output, 24, pos_off as u32);
    write_u32_le(output, 28, pos_bytes as u32);
    write_u32_le(output, 32, nrm_off as u32);
    write_u32_le(output, 36, nrm_bytes as u32);
    write_u32_le(output, 40, uv_off as u32);
    write_u32_le(output, 44, uv_bytes as u32);
    write_u32_le(output, 48, idx_off as u32);
    write_u32_le(output, 52, idx_bytes as u32);
    write_u32_le(output, 56, submesh_count as u32);

    // vertices
    let mut v = 0usize;
    while v < vc {
        let vbase = after_index + v * stride;
        // position (ch0)
        if channel_count > 0 && ch_dim[0] >= 3 && ch_format[0] == 0 {
            let off = vbase + (ch_offset[0] as usize);
            if off + 12 <= after_index + data_size_us {
                let dst = pos_off + v * 12;
                output[dst..dst+12].copy_from_slice(&input[off..off+12]);
            }
        }
        // normal (ch1)
        if channel_count > 1 && ch_dim[1] >= 3 && ch_format[1] == 0 {
            let off = vbase + (ch_offset[1] as usize);
            if off + 12 <= after_index + data_size_us {
                let dst = nrm_off + v * 12;
                output[dst..dst+12].copy_from_slice(&input[off..off+12]);
            }
        }
        // uv0 (ch4)
        if channel_count > 4 && ch_dim[4] >= 2 && ch_format[4] == 0 {
            let off = vbase + (ch_offset[4] as usize);
            if off + 8 <= after_index + data_size_us {
                let dst = uv_off + v * 8;
                output[dst..dst+8].copy_from_slice(&input[off..off+8]);
            }
        }
        v += 1;
    }

    // indices
    if index_format == 0 {
        // copy as-is (u16 LE)
        output[idx_off..idx_off+idx_bytes].copy_from_slice(&input[index_buffer_pos..index_buffer_pos+idx_bytes]);
    } else {
        output[idx_off..idx_off+idx_bytes].copy_from_slice(&input[index_buffer_pos..index_buffer_pos+idx_bytes]);
    }

    output.len() as i64
}

#[no_mangle]
pub extern "C" fn dp_decode(name_ptr: u32, name_len: u32, in_ptr: u32, in_len: u32, out_ptr: u32, out_len: u32) -> i64 {
    if (name_ptr == 0 && name_len != 0) || (in_ptr == 0 && in_len != 0) || (out_ptr == 0 && out_len != 0) || out_len > i32::MAX as u32 {
        return BAD_ARGUMENTS;
    }
    let name: &[u8] = if name_len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(name_ptr as usize as *const u8, name_len as usize) } };
    let input: &[u8] = if in_len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(in_ptr as usize as *const u8, in_len as usize) } };
    let output: &mut [u8] = if out_len == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(out_ptr as usize as *mut u8, out_len as usize) } };

    let wrote = if name == b"unity-mesh-meta-v1" {
        decode_unity_mesh_meta_v1(input, output)
    } else if name == b"unity-asset-info-v1" {
        decode_unity_asset_info_v1(input, output)
    } else if name == b"unity-mesh-v1" {
        decode_unity_mesh_v1(input, output)
    } else if name == b"unity-texture-meta-v1" {
        decode_unity_texture_meta_v1(input, output)
    } else if name == b"unity-material-meta-v1" {
        decode_unity_material_meta_v1(input, output)
    } else if name == b"unity-transform-v1" {
        decode_unity_transform_v1(input, output)
    } else if name == b"unity-meshfilter-v1" {
        decode_unity_meshfilter_v1(input, output)
    } else if name == b"unity-gameobject-meta-v1" {
        decode_unity_gameobject_meta_v1(input, output)
    } else if name == b"unity-gameobject-v1" {
        decode_unity_gameobject_v1(input, output)
    } else if name == b"unity-meshrenderer-meta-v1" {
        decode_unity_meshrenderer_meta_v1(input, output)
    } else if name == b"unity-meshrenderer-v1" {
        decode_unity_meshrenderer_v1(input, output)
    } else if name == b"unity-texture2d-v1" {
        decode_unity_texture2d_v1(input, output)
    } else if name == b"unity-material-v1" {
        decode_unity_material_v1(input, output)
    } else if name == b"unity-texture-rgba-v1" {
        decode_unity_texture_rgba_v1(input, output)
    } else {
        UNSUPPORTED
    };
    if wrote < 0 {
        output.fill(0);
    }
    wrote
}

fn read_u32_be(buf: &[u8], off: usize) -> Option<u32> {
    if off + 4 > buf.len() { return None; }
    Some(((buf[off] as u32) << 24) | ((buf[off+1] as u32) << 16) | ((buf[off+2] as u32) << 8) | (buf[off+3] as u32))
}
fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    if off + 4 > buf.len() { return None; }
    Some((buf[off] as u32) | ((buf[off+1] as u32) << 8) | ((buf[off+2] as u32) << 16) | ((buf[off+3] as u32) << 24))
}
fn read_i32_le(buf: &[u8], off: usize) -> Option<i32> { read_u32_le(buf, off).map(|v| v as i32) }
fn read_i64_le(buf: &[u8], off: usize) -> Option<i64> {
    let lo = read_u32_le(buf, off)? as u64;
    let hi = read_u32_le(buf, off+4)? as u64;
    Some(((hi << 32) | lo) as i64)
}
fn read_f32_le(buf: &[u8], off: usize) -> Option<f32> {
    Some(f32::from_bits(read_u32_le(buf, off)?))
}
fn read_pptr(buf: &[u8], off: usize) -> Option<(i32,i64)> {
    let file_id = read_i32_le(buf, off)?;
    let path_id = read_i64_le(buf, off+4)?;
    Some((file_id, path_id))
}
fn write_f32_le(out: &mut [u8], off: usize, v: f32) { write_u32_le(out, off, v.to_bits()); }
fn write_i64_le(out: &mut [u8], off: usize, v: i64) {
    let u = v as u64;
    write_u32_le(out, off, (u & 0xffff_ffff) as u32);
    write_u32_le(out, off+4, ((u >> 32) & 0xffff_ffff) as u32);
}

fn push_line(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(b'\n');
}

fn read_cstring(buf: &[u8], mut off: usize) -> Option<(String, usize)> {
    let start = off;
    while off < buf.len() && buf[off] != 0 { off += 1; }
    if off >= buf.len() { return None; }
    let s = core::str::from_utf8(&buf[start..off]).ok()?.to_string();
    Some((s, off + 1))
}

fn looks_like_object_table(meta: &[u8], off: usize, count: i32, data_offset: u32, file_size: i64, version: u32) -> bool {
    if count < 1 || count > 500000 { return false; }
    let mut p = off;
    let mut seen = 0i32;
    let check = if count < 8 { count } else { 8 };
    while seen < check {
        if version >= 17 {
            let rem = p % 4;
            if rem != 0 { p += 4 - rem; }
        }
        if p + 24 > meta.len() { return false; }
        let path_id = read_i64_le(meta, p).unwrap_or(i64::MIN);
        let byte_start = read_u32_le(meta, p+8).unwrap_or(u32::MAX);
        let byte_size = read_u32_le(meta, p+12).unwrap_or(u32::MAX);
        let type_index = read_i32_le(meta, p+16).unwrap_or(-999);
        if path_id == 0 { return false; }
        if type_index < -1 || type_index > 100000 { return false; }
        let abs = (data_offset as u64) + (byte_start as u64);
        let end = abs + (byte_size as u64);
        if end > (file_size as u64) { return false; }
        if byte_size > 2_000_000_000 { return false; }
        p += 20; // pathId(8)+byteStart(4)+byteSize(4)+typeIndex(4)
        // v17 has no scriptTypeIndex/classId in object entry; but some versions do. We'll validate loosely.
        seen += 1;
    }
    true
}

fn find_object_table(meta: &[u8], data_offset: u32, file_size: i64, version: u32) -> Option<(usize, i32)> {
    let mut off: usize = 20;
    while off + 4 <= meta.len() {
        let count = read_i32_le(meta, off).unwrap_or(-1);
        if looks_like_object_table(meta, off + 4, count, data_offset, file_size, version) {
            return Some((off + 4, count));
        }
        off += 4;
    }
    None
}

// Minimal Unity SerializedFile lister (v17-ish, Unity 2018.x). Emits archive line + object entries.
#[no_mangle]
pub extern "C" fn dp_list(container_len: i64) -> i64 {
    if container_len < 64 { return BAD_ARGUMENTS; }
    let c = Container::new(container_len);

    // Read header (fixed 20 bytes) + some metadata prefix
    let mut head = [0u8; 64];
    if c.read(0, &mut head).is_err() { return CORRUPT; }

    let metadata_size = match read_u32_be(&head, 0) { Some(v) => v, None => return CORRUPT };
    let file_size = match read_u32_be(&head, 4) { Some(v) => v, None => return CORRUPT };
    let version = match read_u32_be(&head, 8) { Some(v) => v, None => return CORRUPT };
    let data_offset = match read_u32_be(&head, 12) { Some(v) => v, None => return CORRUPT };
    let endian = head[16];
    let le = endian == 0;

    // Raw blob container (.resS/.resource or unknown): expose fixed-size chunk entries.
    let looks_unity = version >= 7 && version <= 100 && (endian == 0 || endian == 1) && (metadata_size as i64) <= container_len;
    if !looks_unity {
        let mut out: Vec<u8> = Vec::new();
        let archive = format!("{{\"archive\":{{\"indexAt\":0,\"indexLength\":0,\"mount\":\"\"}}}}");
        push_line(&mut out, &archive);
        let chunk: u64 = 16 * 1024 * 1024;
        let mut off: u64 = 0;
        let total = container_len as u64;
        while off < total {
            let len = core::cmp::min(chunk, total - off);
            let line = format!("{{\"path\":\"raw/chunk_{:016x}_{:08x}.bin\",\"offset\":{},\"length\":{},\"method\":0,\"size\":{},\"decoder\":\"stored\"}}",
                off, chunk as u32, off, len, len);
            push_line(&mut out, &line);
            off += len;
        }
        unsafe { LAST_OUTPUT.clear(); LAST_OUTPUT.extend_from_slice(&out); return LAST_OUTPUT.len() as i64; }
    }

    // Read metadata block (bounded)
    let meta_len = metadata_size as usize;
    if meta_len > (16 * 1024 * 1024) { return TOO_LARGE; }
    let mut meta = vec![0u8; meta_len];
    if c.read(0, &mut meta).is_err() { return CORRUPT; }

    // Parse version string at offset 20
    let (unity_ver, mut p) = match read_cstring(&meta, 20) { Some(v) => v, None => return CORRUPT };
    // platform int32
    let _platform = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT };
    p += 4;
    if p >= meta.len() { return CORRUPT; }
    let enable_type_tree = meta[p] != 0; p += 1;
    let type_count = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT }; p += 4;
    if type_count < 0 || type_count > 100000 { return CORRUPT; }

    let mut type_class_ids: Vec<i32> = Vec::with_capacity(type_count as usize);
    for _ in 0..type_count {
        let class_id = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT }; p += 4;
        type_class_ids.push(class_id);
        if version >= 16 { p += 1; }
        if version >= 17 { p += 2; }
        if version >= 13 {
            if class_id == 114 || class_id < 0 { p += 16; }
        }
        p += 16; // old type hash
        if enable_type_tree {
            let num_nodes = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT }; p += 4;
            let num_chars = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT }; p += 4;
            let node_size = if version >= 19 { 32 } else { 24 };
            let skip = (num_nodes as usize).saturating_mul(node_size).saturating_add(num_chars as usize);
            p = p.saturating_add(skip);
        }
        if p > meta.len() { return CORRUPT; }
    }

    // bigID padding for v7<v14? for v17 no. object count
    let object_count = match read_i32_le(&meta, p) { Some(v) => v, None => return CORRUPT }; p += 4;
    if object_count < 0 || object_count > 2_000_000 { return CORRUPT; }

    // Best-effort script/externals parsing; if it drifts, fall back to object-table scan.
    let mut p_obj = p;
    let mut object_count: i32 = -1;

    if version >= 11 {
        let script_count = read_i32_le(&meta, p).unwrap_or(-1);
        if script_count >= 0 && script_count < 200000 {
            p += 4;
            let mut ok_scripts = true;
            let mut si = 0;
            while si < script_count {
                if p + 4 > meta.len() { ok_scripts = false; break; }
                let _local_file_index = read_i32_le(&meta, p).unwrap_or(0); p += 4;
                if version >= 14 {
                    if p + 8 > meta.len() { ok_scripts = false; break; }
                    p += 8;
                } else {
                    if p + 4 > meta.len() { ok_scripts = false; break; }
                    p += 4;
                }
                si += 1;
            }
            if ok_scripts { p_obj = p; }
        }
    }

    // Try externals count + externals table (v6+ style: count then entries)
    // Heuristic: if next i32 is small non-negative and following bytes look like externals/objectCount, accept.
    let mut ext_count_guess = read_i32_le(&meta, p_obj).unwrap_or(-1);
    if ext_count_guess >= 0 && ext_count_guess < 1024 {
        // skip externals conservatively by scanning for object table after this region
        // (full externals parsing is format-fragile; scanner below is authoritative)
        let _ = ext_count_guess;
    }

    // Authoritative: scan for object table
    if let Some((obj_off, cnt)) = find_object_table(&meta, data_offset, container_len, version) {
        p = obj_off;
        object_count = cnt;
    } else {
        // fallback to previous position
        p = p_obj;
        object_count = read_i32_le(&meta, p).unwrap_or(-1);
        p += 4;
    }

    if object_count < 0 || object_count > 2_000_000 { return CORRUPT; }

    // Externals: exact v17 table at p_obj (count, then per entry: tempEmpty cstring, GUID(16)+type(4), path cstring).
    let mut externals: Vec<String> = Vec::new();
    let mut exact_ok = false;
    {
        let mut ep = p_obj;
        if let Some(ext_count) = read_i32_le(&meta, ep) {
            if ext_count >= 0 && ext_count <= 10000 {
                let mut q = ep + 4;
                let mut tmp: Vec<String> = Vec::new();
                let mut ok = true;
                let mut ei = 0i32;
                while ei < ext_count {
                    match read_cstring(&meta, q) { Some((_, nq)) => { q = nq; }, None => { ok = false; break; } }
                    if q + 20 > meta.len() { ok = false; break; }
                    q += 20;
                    match read_cstring(&meta, q) {
                        Some((s, nq)) if !s.is_empty() => { tmp.push(s); q = nq; }
                        _ => { ok = false; break; }
                    }
                    ei += 1;
                }
                if ok { externals = tmp; exact_ok = true; }
            }
        }
    }
    if !exact_ok {
    // External refs heuristic (best effort, from whole metadata)

    let mut i = 0usize;
    while i < meta.len() {
        let b = meta[i];
        let is_start = (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z');
        if !is_start { i += 1; continue; }
        let mut j = i;
        while j < meta.len() {
            let c = meta[j];
            let ok = (c >= b'a' && c <= b'z') || (c >= b'A' && c <= b'Z') || (c >= b'0' && c <= b'9')
                || c == b'.' || c == b'_' || c == b'-' || c == b'/' || c == b' ';
            if !ok { break; }
            j += 1;
        }
        let len_s = j - i;
        if len_s >= 5 && j < meta.len() && meta[j] == 0 {
            if let Ok(s) = core::str::from_utf8(&meta[i..j]) {
                let looks = s.ends_with(".assets") || s.ends_with(".resS") || s.ends_with(".resource")
                    || s.contains("unity_builtin") || s.contains("unity default resources") || s.contains("globalgamemanagers");
                if looks {
                    if externals.last().map(|x| x.as_str()) != Some(s) { externals.push(s.to_string()); }
                }
            }
            i = j + 1;
        } else {
            i = if j > i { j } else { i + 1 };
        }
    }

    }

    // Fingerprint to avoid cross-container path collisions (multiple containers are listed/merged).
    let fp = format!("sf_{:x}_{:x}_{:x}", metadata_size, data_offset as u32, (container_len as u64));

    let mut out: Vec<u8> = Vec::new();
    let archive = format!("{{\"archive\":{{\"indexAt\":0,\"indexLength\":{},\"mount\":\"\"}}}}", metadata_size);
    push_line(&mut out, &archive);
    for (idx, ext) in externals.iter().enumerate() {
        let line = format!("{{\"path\":\"__unity__/{}/externals/{}.txt\",\"offset\":0,\"length\":0,\"method\":0,\"size\":0,\"decoder\":\"stored\",\"external\":\"{}\"}}", fp, idx+1, ext.replace('\\', "/"));
        push_line(&mut out, &line);
    }

    let mut emitted = 0i32;
    let mut k = 0i32;
    while k < object_count {
        if version >= 17 {
            let rem = p % 4;
            if rem != 0 { p += 4 - rem; }
        }
        if p + 24 > meta.len() { break; }
        let path_id = read_i64_le(&meta, p).unwrap_or(0); p += 8;
        let byte_start = read_u32_le(&meta, p).unwrap_or(0); p += 4;
        let byte_size = read_u32_le(&meta, p).unwrap_or(0); p += 4;
        let type_index = read_i32_le(&meta, p).unwrap_or(-1); p += 4;

        let class_id = if type_index >= 0 && (type_index as usize) < type_class_ids.len() { type_class_ids[type_index as usize] } else { -1 };
        let abs_off = (data_offset as u64).saturating_add(byte_start as u64);
        let end64 = abs_off.saturating_add(byte_size as u64);

        // Hard safety: only emit entries fully inside container.
        if abs_off >= (container_len as u64) || end64 > (container_len as u64) || byte_size == 0 {
            k += 1;
            continue;
        }

        let kind = match class_id {
            43 => Some("meshes"),
            28 => Some("textures"),
            21 => Some("materials"),
            1 => Some("gameobjects"),
            4 => Some("transforms"),
            33 => Some("meshfilters"),
            23 => Some("meshrenderers"),
            114 => Some("monobehaviours"),
            _ => None,
        };

        // Only emit useful classes to keep listing size sane for Dreamport preparation.
        if let Some(kind_name) = kind {
            let line = format!("{{\"path\":\"{}/{}/{}/class_{}.bin\",\"offset\":{},\"length\":{},\"method\":0,\"size\":{},\"decoder\":\"stored\"}}",
                fp, kind_name, path_id, class_id, abs_off, byte_size, byte_size);
            push_line(&mut out, &line);
            emitted += 1;
        }

        k += 1;
        if emitted >= 4000 { break; }
    }

    unsafe {
        LAST_OUTPUT.clear();
        LAST_OUTPUT.extend_from_slice(&out);
        LAST_OUTPUT.len() as i64
    }
}



