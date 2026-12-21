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

const DESCRIPTION: &[u8] = br#"{"readers":["boneworks-unity-assets"],"decoders":["unity-mesh-meta-v1","unity-asset-info-v1"]}"#;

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
        // simple FNV-1a hash of name bytes for quick identification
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
    let _le = endian == 0;

    if version < 7 || version > 100 { return UNSUPPORTED; }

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

    // Parse script types (v11+) to advance offset, then collect externals (heuristic scan)
    if version >= 11 {
        let script_count = read_i32_le(&meta, p).unwrap_or(0); p += 4;
        for _ in 0..script_count.max(0) {
            if p + 4 > meta.len() { break; }
            let _local_file_index = read_i32_le(&meta, p).unwrap_or(0); p += 4;
            if version >= 14 {
                let rem = p % 4; if rem != 0 { p += 4-rem; }
                p += 8;
            } else {
                p += 4;
            }
        }
    }
    // External refs heuristic (null-terminated path-like strings in remaining metadata)
    let mut externals: Vec<String> = Vec::new();
    let mut i = p;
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

    let mut out: Vec<u8> = Vec::new();
    // archive line (indexAt/indexLength = metadata range)
    let archive = format!("{{\"archive\":{{\"indexAt\":0,\"indexLength\":{},\"mount\":\"\"}}}}", metadata_size);
    push_line(&mut out, &archive);
    // info line as pseudo-entry
    let info = format!("{{\"path\":\"__unity__/info.json\",\"offset\":0,\"length\":{},\"method\":0,\"size\":{},\"decoder\":\"stored\"}}", metadata_size, metadata_size);
    push_line(&mut out, &info);
    // externals as info entries
    for (idx, ext) in externals.iter().enumerate() {
        let line = format!("{{\"path\":\"__unity__/externals/{}.txt\",\"offset\":0,\"length\":0,\"method\":0,\"size\":0,\"decoder\":\"stored\",\"external\":\"{}\"}}", idx+1, ext.replace('\\', "/"));
        push_line(&mut out, &line);
    }

    let mut emitted = 0i32;
    for _i in 0..object_count {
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

        // Emit typed paths for useful asset classes + generic fallback (capped)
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

        if let Some(k) = kind {
            let line = format!("{{\"path\":\"{}/{}/class_{}.bin\",\"offset\":{},\"length\":{},\"method\":0,\"size\":{},\"decoder\":\"stored\"}}",
                k, path_id, class_id, abs_off, byte_size, byte_size);
            push_line(&mut out, &line);
            emitted += 1;
        } else if emitted < 8000 {
            let line = format!("{{\"path\":\"objects/{}/class_{}.bin\",\"offset\":{},\"length\":{},\"method\":0,\"size\":{},\"decoder\":\"stored\"}}",
                path_id, class_id, abs_off, byte_size, byte_size);
            push_line(&mut out, &line);
            emitted += 1;
        }
    }

    unsafe {
        LAST_OUTPUT.clear();
        LAST_OUTPUT.extend_from_slice(&out);
        LAST_OUTPUT.len() as i64
    }
}



