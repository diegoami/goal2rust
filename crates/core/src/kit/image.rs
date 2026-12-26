//! T76: the images the kit takes and gives back (`original_match/image.py`, `port/tables.py`): GOAL.EXE's constant tables, goal2's state
//! (`original_match.state/2`) in and out, and the readers of the image's own text.
use crate::mem::MEM_SIZE;
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const DS_PARAGRAPH: u32 = 0x2581;
pub const DS_INIT: usize = 0x7B70;
pub const MODULE_SIZE: usize = (DS_PARAGRAPH as usize) * 16 + DS_INIT;
pub const STATE_SCHEMA: &str = "original_match.state/2";
pub const PLAYERS_PTR: u16 = 0xA91B;
pub const PLAYER_SIZE: usize = 0x14;
pub const N_PLAYERS: usize = 3061;
pub const COUNTRIES_PTR: u16 = 0xA917;
pub const COUNTRY_SIZE: usize = 0xBF;
pub const N_COUNTRIES: usize = 129;
pub const MANAGERS_PTR: u16 = 0xA91F;
pub const FIXTURES_PTR: u16 = 0xA92B;
pub const FIXTURE_SIZE: usize = 8;
pub const GAME_PTR: u16 = 0xA923;
pub const TACTICS: usize = 0x2D;
pub const MANAGER: usize = 0x2E;
pub const NAMES_PTR: u16 = 0x9B6C;
pub const NAME_LEN: usize = 11;
pub const TEMPLATES: u32 = 0x00BE;
pub const TEMPLATE_STRIDE: usize = 0x15;
pub const N_TEMPLATES: u32 = 67;

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// A table in static/goal-exe/data's hex format (`port/tables.py` `from_hex`).
pub fn from_hex(text: &str) -> Result<Vec<u8>, String> {
    let rows: Vec<&str> = text.lines().filter(|l| !l.is_empty() && !l.starts_with(';')).collect();
    let word = |s: &str| usize::from_str_radix(s, 16).map_err(|_| format!("tables: not hex: {s}"));
    let base = match rows.first() {
        Some(r) => word(r.split_whitespace().next().unwrap_or("0"))?,
        None => 0,
    };
    let mut out = Vec::new();
    let mut previous: Vec<u8> = Vec::new();
    for (i, line) in rows.iter().enumerate() {
        if line.trim() == "*" {
            let next = rows.get(i + 1).ok_or("tables: a repeat with no following row")?;
            let end = word(next.split_whitespace().next().unwrap_or(""))? - base;
            if previous.is_empty() {
                return Err("tables: a repeat with no row before it".to_string());
            }
            while out.len() < end {
                out.extend_from_slice(&previous);
            }
            continue;
        }
        let head: Vec<&str> = line.split('|').next().unwrap_or("").split_whitespace().collect();
        if head.len() == 1 {
            break;
        }
        previous = head[1..].iter().map(|x| word(x).map(|v| v as u8)).collect::<Result<_, _>>()?;
        out.extend_from_slice(&previous);
    }
    Ok(out)
}

/// GOAL.EXE's constant tables: `ds` (DS:0000..7B6F) and the code segments' data areas, as (offset from the load segment, bytes).
pub struct Tables {
    pub ds: Vec<u8>,
    pub code_data: Vec<(usize, Vec<u8>)>,
    pub sha_ds: String,
    pub sha_code: String,
}

impl Tables {
    /// From the three files of the tables' folder; refused unless both tables have the manifest's digests.
    pub fn load(manifest: &str, ds_hex: &str, code_hex: &str) -> Result<Tables, String> {
        let manifest: Value = serde_json::from_str(manifest).map_err(|e| format!("tables: manifest: {e}"))?;
        let ds = from_hex(ds_hex)?;
        let code = from_hex(code_hex)?;
        let (sha_ds, sha_code) = (sha256_hex(&ds), sha256_hex(&code));
        if manifest["sha256"]["ds"].as_str() != Some(sha_ds.as_str()) || manifest["sha256"]["code_data"].as_str() != Some(sha_code.as_str()) {
            return Err("tables: they differ from their manifest's digests".to_string());
        }
        if manifest["ds"]["length"].as_u64() != Some(DS_INIT as u64) || ds.len() != DS_INIT {
            return Err("tables: the data table is not DS:0000..7B6F".to_string());
        }
        let mut code_data = Vec::new();
        let mut at = 0;
        for area in manifest["code_data"].as_array().ok_or("tables: no code_data areas")? {
            let (off, n) = (area[0].as_u64().ok_or("tables: area")? as usize, area[1].as_u64().ok_or("tables: area")? as usize);
            let bytes = code.get(at..at + n).ok_or("tables: the code-data table is shorter than its manifest")?;
            code_data.push((off, bytes.to_vec()));
            at += n;
        }
        if at != code.len() {
            return Err("tables: the code-data table's length differs from its manifest".to_string());
        }
        Ok(Tables { ds, code_data, sha_ds, sha_code })
    }
}

/// The original's memory outside a match, as `Image` holds it: the component's header, the memory and the load segment.
pub struct Image {
    pub header: Vec<u8>,
    pub memory: Vec<u8>,
    pub load: u16,
}

fn unhex(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("state: odd hex".to_string());
    }
    (0..s.len() / 2).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).map_err(|_| "state: not hex".to_string())).collect()
}

impl Image {
    /// `Image.from_state`: the state's memory with the tables in the load module's place and the changed initialised and code-data bytes
    /// put back. Every entry is checked before it is written.
    pub fn from_state(state: &Value, tables: &Tables) -> Result<Image, String> {
        if state["schema"].as_str() != Some(STATE_SCHEMA) {
            return Err(format!("not a state of schema {STATE_SCHEMA}"));
        }
        if state["tables_sha256"]["ds"].as_str() != Some(tables.sha_ds.as_str())
            || state["tables_sha256"]["code_data"].as_str() != Some(tables.sha_code.as_str())
        {
            return Err("the state was made against other tables".to_string());
        }
        let entries = |key: &str, inside: &dyn Fn(u64) -> bool| -> Result<Vec<(usize, u8)>, String> {
            let list = state[key].as_array().ok_or_else(|| format!("the state has no {key} list"))?;
            list.iter()
                .map(|e| match (e.as_array().map(Vec::len), e[0].as_u64(), e[1].as_u64()) {
                    (Some(2), Some(o), Some(v)) if inside(o) && v <= 255 => Ok((o as usize, v as u8)),
                    _ => Err(format!("the state's {key} entry {e} is not a byte inside its table")),
                })
                .collect()
        };
        let initialised = entries("initialised", &|o| (o as usize) < DS_INIT)?;
        let code = entries("code_data", &|o| tables.code_data.iter().any(|(off, raw)| (*off..off + raw.len()).contains(&(o as usize))))?;
        let load = state["load"].as_u64().filter(|&l| l <= 0xFFFF).ok_or("state: load")? as u16;
        let packed = base64::engine::general_purpose::STANDARD
            .decode(state["memory"].as_str().ok_or("state: memory")?)
            .map_err(|e| format!("state: memory: {e}"))?;
        let mut memory = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&packed, 64 << 20).map_err(|e| format!("state: memory: {e:?}"))?;
        if memory.len() < MEM_SIZE as usize {
            return Err("the state's memory is shorter than the guest's".to_string());
        }
        let module = load as usize * 16;
        if module + MODULE_SIZE > MEM_SIZE as usize || memory[module..module + MODULE_SIZE].iter().any(|&b| b != 0) {
            return Err("the state holds bytes of GOAL.EXE's load module: a state leaves them out".to_string());
        }
        let ds = module + DS_PARAGRAPH as usize * 16;
        memory[ds..ds + tables.ds.len()].copy_from_slice(&tables.ds);
        for (off, raw) in &tables.code_data {
            memory[module + off..module + off + raw.len()].copy_from_slice(raw);
        }
        for (off, value) in code {
            memory[module + off] = value;
        }
        for (off, value) in initialised {
            memory[ds + off] = value;
        }
        Ok(Image { header: unhex(state["header"].as_str().ok_or("state: header")?)?, memory, load })
    }

    /// `state_of`: goal2's state in this memory. The memory is compressed as the reader expects (zlib); its bytes need not be the ones
    /// Python's zlib writes.
    pub fn state_of(header: &[u8], memory: &[u8], load: u16, tables: &Tables) -> Value {
        let mut memory = memory.to_vec();
        let module = load as usize * 16;
        let ds = module + DS_PARAGRAPH as usize * 16;
        let changed: Vec<Value> = tables.ds.iter().enumerate().filter(|(i, &b)| memory[ds + i] != b)
            .map(|(i, _)| json!([i, memory[ds + i]])).collect();
        let mut code = Vec::new();
        for (off, raw) in &tables.code_data {
            for (i, &b) in raw.iter().enumerate() {
                if memory[module + off + i] != b {
                    code.push(json!([off + i, memory[module + off + i]]));
                }
            }
        }
        memory[module..module + MODULE_SIZE].fill(0);
        let hex: String = header.iter().map(|b| format!("{b:02x}")).collect();
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&memory, 9);
        json!({"schema": STATE_SCHEMA, "load": load, "header": hex,
               "tables_sha256": {"ds": tables.sha_ds, "code_data": tables.sha_code},
               "initialised": changed, "code_data": code,
               "memory": base64::engine::general_purpose::STANDARD.encode(packed)})
    }
}

/// The upper half of code page 437; the lower half is ASCII (control codes included, as Python's codec decodes them).
const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

pub fn cp437(bytes: &[u8]) -> String {
    let high: Vec<char> = CP437.chars().collect();
    bytes.iter().map(|&b| if b < 128 { b as char } else { high[b as usize - 128] }).collect()
}

/// `" ".join(text.split())` with Python's notion of white space.
pub fn join_words(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hex_format_repeats_the_row_before_a_star() {
        let t = "; a comment\n0000 01 02 |..|\n*\n0006 03 |.|\n0007\n";
        assert_eq!(from_hex(t).unwrap(), vec![1, 2, 1, 2, 1, 2, 3]);
    }

    #[test]
    fn page_437_has_its_two_halves() {
        assert_eq!(CP437.chars().count(), 128);
        assert_eq!(cp437(&[0x41, 0x80, 0x84, 0x99, 0xE1, 0xFF]), "AÇäÖß\u{a0}");
        assert_eq!(join_words("  a\u{a0}b\x1c c \n"), "a b c");
    }
}
