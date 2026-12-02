//! Reads Chronofoil captures (`.cfcap`) and prints zone packets, so specific packets can be studied
//! (and shared) without handing over the whole capture.
//!
//! Only the zone protocol is read. Chat and lobby traffic, which contain messages and account
//! information, are skipped entirely.
//!
//! The capture format is described by https://github.com/ProjectChronofoil/Chronofoil.CaptureFile:
//! a ZIP with a `Data` entry, which is a zstd stream of length-delimited `CaptureFrame` protobuf messages.
//! Frames are stored decompressed and deobfuscated.

use std::collections::HashMap;
use std::io::Read;

const USAGE: &str = "\
Usage:
  kawari-capture-dump <capture.cfcap> summary [options]
      Lists every zone packet (time, direction, opcode, size), without its contents.
  kawari-capture-dump <capture.cfcap> find <number> [options]
      Prints the packets whose contents include <number> as a 16-bit or 32-bit value, with their bytes.
  kawari-capture-dump <capture.cfcap> opcode <opcode> [<opcode>...] [options]
      Prints the packets with these opcodes, with their bytes.

Options:
  --from HH:MM:SS     Only packets at or after this time.
  --to HH:MM:SS       Only packets at or before this time.
  --utc-offset <h>    Show times in your timezone, e.g. -6. Times are UTC by default.
  --opcodes <file>    Path to Kawari's opcodes.yml, for packet names
                      (default: resources/data/opcodes.yml).";

/// Protocol values from the capture file's protobuf schema.
const PROTOCOL_ZONE: u64 = 1;
/// Direction values from the capture file's protobuf schema.
const DIRECTION_RX: u64 = 1;

const FRAME_HEADER_SIZE: usize = 40;
const SEGMENT_HEADER_SIZE: usize = 16;
const IPC_HEADER_SIZE: usize = 16;
const SEGMENT_TYPE_IPC: u16 = 3;

/// One IPC packet taken out of a frame.
struct Packet {
    /// Milliseconds since the Unix epoch, from the frame header.
    timestamp_ms: u64,
    /// True for server to client.
    from_server: bool,
    opcode: u16,
    source_actor: u32,
    target_actor: u32,
    /// Bytes after the IPC header.
    data: Vec<u8>,
}

enum Mode {
    Summary,
    Find(u32),
    Opcodes(Vec<u16>),
}

struct Options {
    capture: String,
    mode: Mode,
    from: Option<u32>,
    to: Option<u32>,
    utc_offset_hours: i64,
    opcodes_path: String,
}

fn main() {
    let options = match parse_args(std::env::args().skip(1).collect()) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("{err}\n\n{USAGE}");
            std::process::exit(1);
        }
    };

    let names = load_opcode_names(&options.opcodes_path);
    if names.is_empty() {
        eprintln!(
            "Note: couldn't read packet names from {}, only opcode numbers will be shown.",
            options.opcodes_path
        );
    }

    let packets = match read_zone_packets(&options.capture) {
        Ok(packets) => packets,
        Err(err) => {
            eprintln!("Failed to read {}: {err}", options.capture);
            std::process::exit(1);
        }
    };

    let mut shown = 0;
    for packet in &packets {
        let seconds_of_day = seconds_of_day(packet.timestamp_ms, options.utc_offset_hours);
        if options.from.is_some_and(|from| seconds_of_day < from)
            || options.to.is_some_and(|to| seconds_of_day > to)
        {
            continue;
        }

        let show_bytes = match &options.mode {
            Mode::Summary => false,
            Mode::Find(value) => {
                if !contains_value(&packet.data, *value) {
                    continue;
                }
                true
            }
            Mode::Opcodes(opcodes) => {
                if !opcodes.contains(&packet.opcode) {
                    continue;
                }
                true
            }
        };

        print_packet(packet, &names, options.utc_offset_hours, show_bytes);
        shown += 1;
    }

    eprintln!(
        "{shown} of {} zone packets shown. Packet names come from Kawari's opcodes for its supported game version; if the capture is from another version, some names may be wrong.",
        packets.len()
    );
}

fn parse_args(args: Vec<String>) -> Result<Options, String> {
    let mut args = args.into_iter();
    let capture = args.next().ok_or("Missing the capture file.")?;
    let mode_name = args
        .next()
        .ok_or("Missing the mode (summary, find or opcode).")?;

    let mut positional = Vec::new();
    let mut from = None;
    let mut to = None;
    let mut utc_offset_hours = 0;
    let mut opcodes_path = "resources/data/opcodes.yml".to_string();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--from" => from = Some(parse_time(&args.next().ok_or("--from needs a time")?)?),
            "--to" => to = Some(parse_time(&args.next().ok_or("--to needs a time")?)?),
            "--utc-offset" => {
                utc_offset_hours = args
                    .next()
                    .ok_or("--utc-offset needs a number")?
                    .parse()
                    .map_err(|_| "--utc-offset must be a whole number of hours")?
            }
            "--opcodes" => opcodes_path = args.next().ok_or("--opcodes needs a path")?,
            _ => positional.push(arg),
        }
    }

    let mode = match mode_name.as_str() {
        "summary" => Mode::Summary,
        "find" => {
            let value = positional.first().ok_or("find needs a number")?;
            Mode::Find(parse_number(value)?)
        }
        "opcode" => {
            if positional.is_empty() {
                return Err("opcode needs at least one opcode".to_string());
            }
            let opcodes = positional
                .iter()
                .map(|x| parse_number(x).map(|x| x as u16))
                .collect::<Result<Vec<_>, _>>()?;
            Mode::Opcodes(opcodes)
        }
        other => return Err(format!("Unknown mode {other}.")),
    };

    Ok(Options {
        capture,
        mode,
        from,
        to,
        utc_offset_hours,
        opcodes_path,
    })
}

/// Parses decimal or 0x-prefixed hexadecimal numbers.
fn parse_number(value: &str) -> Result<u32, String> {
    let parsed = match value.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => value.parse(),
    };
    parsed.map_err(|_| format!("{value} isn't a valid number"))
}

/// Parses HH:MM:SS into seconds since midnight.
fn parse_time(value: &str) -> Result<u32, String> {
    let parts: Vec<u32> = value
        .split(':')
        .map(|x| x.parse::<u32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("{value} isn't a valid HH:MM:SS time"))?;
    match parts.as_slice() {
        [h, m, s] => Ok(h * 3600 + m * 60 + s),
        [h, m] => Ok(h * 3600 + m * 60),
        _ => Err(format!("{value} isn't a valid HH:MM:SS time")),
    }
}

fn seconds_of_day(timestamp_ms: u64, utc_offset_hours: i64) -> u32 {
    let seconds = (timestamp_ms / 1000) as i64 + utc_offset_hours * 3600;
    seconds.rem_euclid(86400) as u32
}

fn format_time(timestamp_ms: u64, utc_offset_hours: i64) -> String {
    let seconds = seconds_of_day(timestamp_ms, utc_offset_hours);
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
        timestamp_ms % 1000
    )
}

/// Whether `data` contains `value` as a little-endian u16 (if it fits) or u32.
fn contains_value(data: &[u8], value: u32) -> bool {
    if value <= u16::MAX as u32 {
        let needle = (value as u16).to_le_bytes();
        if data.windows(2).any(|window| window == needle) {
            return true;
        }
    }
    let needle = value.to_le_bytes();
    data.windows(4).any(|window| window == needle)
}

/// Returns (server to client, client to server) opcode name tables.
fn load_opcode_names(path: &str) -> HashMap<(bool, u16), String> {
    let mut names = HashMap::new();
    let Ok(contents) = std::fs::read_to_string(path) else {
        return names;
    };
    let Ok(yaml) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(&contents) else {
        return names;
    };
    let Some(mapping) = yaml.as_mapping() else {
        return names;
    };

    for (key, entries) in mapping {
        let key = key.as_str().unwrap_or_default();
        if !key.contains("Zone") {
            continue;
        }
        let from_server = key.starts_with("Server");
        for entry in entries.as_sequence().into_iter().flatten() {
            if let (Some(name), Some(opcode)) = (
                entry.get("name").and_then(|x| x.as_str()),
                entry.get("opcode").and_then(|x| x.as_u64()),
            ) {
                names.insert((from_server, opcode as u16), name.to_string());
            }
        }
    }
    names
}

fn print_packet(
    packet: &Packet,
    names: &HashMap<(bool, u16), String>,
    utc_offset_hours: i64,
    show_bytes: bool,
) {
    let direction = if packet.from_server { "S->C" } else { "C->S" };
    let name = names
        .get(&(packet.from_server, packet.opcode))
        .map(|x| x.as_str())
        .unwrap_or("?");
    println!(
        "{} {direction} opcode {:5} (0x{:04X}) {:<28} {:5} bytes  actors {:08X} -> {:08X}",
        format_time(packet.timestamp_ms, utc_offset_hours),
        packet.opcode,
        packet.opcode,
        name,
        packet.data.len(),
        packet.source_actor,
        packet.target_actor,
    );

    if show_bytes {
        for (i, chunk) in packet.data.chunks(16).enumerate() {
            let hex: Vec<String> = chunk.iter().map(|x| format!("{x:02X}")).collect();
            println!("    {:04X}: {}", i * 16, hex.join(" "));
        }
    }
}

/// Reads every zone IPC packet in the capture.
fn read_zone_packets(path: &str) -> Result<Vec<Packet>, String> {
    let file = std::fs::File::open(path).map_err(|err| err.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| err.to_string())?;

    let mut compressed = Vec::new();
    archive
        .by_name("Data")
        .map_err(|err| format!("no Data entry ({err}), is this a Chronofoil capture?"))?
        .read_to_end(&mut compressed)
        .map_err(|err| err.to_string())?;

    let mut data = Vec::new();
    ruzstd::decoding::StreamingDecoder::new(compressed.as_slice())
        .map_err(|err| format!("couldn't decompress Data: {err}"))?
        .read_to_end(&mut data)
        .map_err(|err| format!("couldn't decompress Data: {err}"))?;

    let mut packets = Vec::new();
    let mut cursor = data.as_slice();
    while !cursor.is_empty() {
        let Some(length) = read_varint(&mut cursor) else {
            break;
        };
        let length = length as usize;
        if length > cursor.len() {
            break; // truncated, likely an unfinished capture
        }
        let (message, rest) = cursor.split_at(length);
        cursor = rest;

        let Some((protocol, direction, frame)) = parse_capture_frame(message) else {
            continue;
        };
        if protocol != PROTOCOL_ZONE {
            continue;
        }
        read_frame_packets(frame, direction == DIRECTION_RX, &mut packets);
    }

    Ok(packets)
}

/// Parses a `CaptureFrame` message into (protocol, direction, frame bytes).
fn parse_capture_frame(message: &[u8]) -> Option<(u64, u64, &[u8])> {
    let mut protocol = 0;
    let mut direction = 0;
    let mut frame = None;

    for (field, value) in protobuf_fields(message) {
        match (field, value) {
            (1, FieldValue::Bytes(header)) => {
                for (field, value) in protobuf_fields(header) {
                    match (field, value) {
                        (1, FieldValue::Varint(x)) => protocol = x,
                        (2, FieldValue::Varint(x)) => direction = x,
                        _ => {}
                    }
                }
            }
            (2, FieldValue::Bytes(bytes)) => frame = Some(bytes),
            _ => {}
        }
    }

    Some((protocol, direction, frame?))
}

/// Splits a game frame into its IPC packets.
fn read_frame_packets(frame: &[u8], from_server: bool, packets: &mut Vec<Packet>) {
    if frame.len() < FRAME_HEADER_SIZE {
        return;
    }
    let timestamp_ms = u64::from_le_bytes(frame[16..24].try_into().unwrap());
    let count = u16::from_le_bytes(frame[30..32].try_into().unwrap());

    let mut offset = FRAME_HEADER_SIZE;
    for _ in 0..count {
        if offset + SEGMENT_HEADER_SIZE > frame.len() {
            break;
        }
        let segment = &frame[offset..];
        let size = u32::from_le_bytes(segment[0..4].try_into().unwrap()) as usize;
        if size < SEGMENT_HEADER_SIZE || offset + size > frame.len() {
            break;
        }
        let source_actor = u32::from_le_bytes(segment[4..8].try_into().unwrap());
        let target_actor = u32::from_le_bytes(segment[8..12].try_into().unwrap());
        let segment_type = u16::from_le_bytes(segment[12..14].try_into().unwrap());

        if segment_type == SEGMENT_TYPE_IPC && size >= SEGMENT_HEADER_SIZE + IPC_HEADER_SIZE {
            let ipc = &segment[SEGMENT_HEADER_SIZE..size];
            packets.push(Packet {
                timestamp_ms,
                from_server,
                opcode: u16::from_le_bytes(ipc[2..4].try_into().unwrap()),
                source_actor,
                target_actor,
                data: ipc[IPC_HEADER_SIZE..].to_vec(),
            });
        }

        offset += size;
    }
}

enum FieldValue<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

/// Minimal protobuf reader: yields (field number, value) for varint and length-delimited fields.
fn protobuf_fields(mut message: &[u8]) -> Vec<(u64, FieldValue<'_>)> {
    let mut fields = Vec::new();
    while let Some(key) = read_varint(&mut message) {
        let field = key >> 3;
        match key & 7 {
            0 => match read_varint(&mut message) {
                Some(value) => fields.push((field, FieldValue::Varint(value))),
                None => break,
            },
            2 => {
                let Some(length) = read_varint(&mut message) else {
                    break;
                };
                let length = length as usize;
                if length > message.len() {
                    break;
                }
                let (bytes, rest) = message.split_at(length);
                fields.push((field, FieldValue::Bytes(bytes)));
                message = rest;
            }
            1 if message.len() >= 8 => message = &message[8..],
            5 if message.len() >= 4 => message = &message[4..],
            _ => break,
        }
    }
    fields
}

fn read_varint(data: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = data.split_first()?;
        *data = rest;
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn varint(mut value: u64) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            let byte = (value & 0x7F) as u8;
            value >>= 7;
            if value == 0 {
                out.push(byte);
                return out;
            }
            out.push(byte | 0x80);
        }
    }

    fn length_delimited(field: u64, bytes: &[u8]) -> Vec<u8> {
        let mut out = varint(field << 3 | 2);
        out.extend(varint(bytes.len() as u64));
        out.extend_from_slice(bytes);
        out
    }

    fn fake_frame(timestamp_ms: u64, opcode: u16, payload: &[u8]) -> Vec<u8> {
        let mut ipc = vec![0x14, 0x00];
        ipc.extend_from_slice(&opcode.to_le_bytes());
        ipc.extend_from_slice(&[0; 12]);
        ipc.extend_from_slice(payload);

        let mut segment = ((SEGMENT_HEADER_SIZE + ipc.len()) as u32)
            .to_le_bytes()
            .to_vec();
        segment.extend_from_slice(&0x1111u32.to_le_bytes());
        segment.extend_from_slice(&0x2222u32.to_le_bytes());
        segment.extend_from_slice(&SEGMENT_TYPE_IPC.to_le_bytes());
        segment.extend_from_slice(&[0, 0]);
        segment.extend(ipc);

        let mut frame = vec![0u8; FRAME_HEADER_SIZE];
        frame[16..24].copy_from_slice(&timestamp_ms.to_le_bytes());
        frame[24..28].copy_from_slice(&((FRAME_HEADER_SIZE + segment.len()) as u32).to_le_bytes());
        frame[30..32].copy_from_slice(&1u16.to_le_bytes());
        frame.extend(segment);
        frame
    }

    #[test]
    fn reads_capture_frames() {
        let header = [
            varint(1 << 3),
            varint(PROTOCOL_ZONE),
            varint(2 << 3),
            varint(DIRECTION_RX),
        ]
        .concat();
        let frame = fake_frame(1_700_000_000_123, 0x1234, &[0x37, 0x01, 0x02]);
        let message = [length_delimited(1, &header), length_delimited(2, &frame)].concat();

        let (protocol, direction, frame_bytes) = parse_capture_frame(&message).unwrap();
        assert_eq!((protocol, direction), (PROTOCOL_ZONE, DIRECTION_RX));

        let mut packets = Vec::new();
        read_frame_packets(frame_bytes, true, &mut packets);
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].opcode, 0x1234);
        assert_eq!(packets[0].timestamp_ms, 1_700_000_000_123);
        assert_eq!(packets[0].data, vec![0x37, 0x01, 0x02]);
        assert!(contains_value(&packets[0].data, 311));
        assert!(!contains_value(&packets[0].data, 312));
    }

    #[test]
    fn reads_a_whole_capture_file() {
        use std::io::Write;

        let zone_header = [
            varint(1 << 3),
            varint(PROTOCOL_ZONE),
            varint(2 << 3),
            varint(DIRECTION_RX),
        ]
        .concat();
        let chat_header = [
            varint(1 << 3),
            varint(2),
            varint(2 << 3),
            varint(DIRECTION_RX),
        ]
        .concat();
        let mut stream = Vec::new();
        for (header, frame) in [
            (&zone_header, fake_frame(1_000, 0x10, &[0x37, 0x01])),
            (&chat_header, fake_frame(2_000, 0x20, &[0x37, 0x01])),
            (&zone_header, fake_frame(3_000, 0x30, &[0xAA])),
        ] {
            let message = [length_delimited(1, header), length_delimited(2, &frame)].concat();
            stream.extend(varint(message.len() as u64));
            stream.extend(message);
        }
        let compressed = ruzstd::encoding::compress_to_vec(
            stream.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );

        let path = std::env::temp_dir().join("kawari-capture-dump-test.cfcap");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            zip.start_file("Data", options).unwrap();
            zip.write_all(&compressed).unwrap();
            zip.finish().unwrap();
        }

        let packets = read_zone_packets(path.to_str().unwrap()).unwrap();
        std::fs::remove_file(&path).ok();

        // The chat frame must be skipped
        let opcodes: Vec<u16> = packets.iter().map(|x| x.opcode).collect();
        assert_eq!(opcodes, vec![0x10, 0x30]);
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_time("01:02:03").unwrap(), 3723);
        assert_eq!(format_time(3_723_456, 0), "01:02:03.456");
        assert_eq!(format_time(3_723_456, -2), "23:02:03.456");
    }
}
