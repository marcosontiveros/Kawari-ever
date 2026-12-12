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
  kawari-capture-dump <capture.cfcap> combat [options]
      Prints combat already decoded: enemies appearing (level and HP), casts, every hit with its
      damage, HP changes, and your class/level. No names or account details are printed.
  kawari-capture-dump <capture.cfcap> events [options]
      Prints the event and quest flow already decoded: talking to NPCs, events starting and
      finishing, scenes and their parameters, the client's answers, quests being accepted,
      updated (sequence and variables) and finished, and zone changes. No names or account details are printed.
  kawari-capture-dump <capture.cfcap> full [options]
      events and combat together, in order: quests, scenes, unlocks, EXP, loot, hits, casts...
      With --all, also every other small server packet in hex (movement is always left out).
      Meant for captures with several things at once; use --from/--to to keep it short.
  kawari-capture-dump <capture.cfcap> check [options]
      Compares every opcode in the capture with Kawari's opcodes.yml: whether Kawari knows it,
      and whether the packet size matches. Only prints opcodes, names and sizes, no contents.

Options:
  --from HH:MM:SS     Only packets at or after this time.
  --to HH:MM:SS       Only packets at or before this time.
  --utc-offset <h>    Show times in your timezone, e.g. -6. Times are UTC by default.
  --actor <id>        Only packets sent by or about this actor (hexadecimal, as printed, e.g. 40003FB4).
                      Can be given several times.
  --opcodes <file>    Path to Kawari's opcodes.yml, for packet names
                      (default: resources/data/opcodes.yml).
  --all               events/full modes: also print the other small server packets in hex,
                      to find what retail sends. Use it with --from/--to around the moment you care about.
                      Packets that may carry names or chat text are skipped, and so is movement.
  --max-size <bytes>  With --all, the biggest packet printed in hex (default 64). Raise it (e.g. 512)
                      to see bigger packets like status lists or the hunting log.";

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
    Check,
    Combat,
    Events,
    /// Events and combat together, with the same filters as events.
    Full,
}

struct Options {
    capture: String,
    mode: Mode,
    from: Option<u32>,
    to: Option<u32>,
    utc_offset_hours: i64,
    opcodes_path: String,
    /// If not empty, only packets whose source or target actor is one of these.
    actors: Vec<u32>,
    /// events/full modes: also print the undecoded small server packets in hex.
    all: bool,
    /// Biggest packet `all` prints.
    max_size: usize,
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

    if let Mode::Check = options.mode {
        let packets: Vec<&Packet> = packets
            .iter()
            .filter(|packet| {
                let seconds_of_day = seconds_of_day(packet.timestamp_ms, options.utc_offset_hours);
                !(options.from.is_some_and(|from| seconds_of_day < from)
                    || options.to.is_some_and(|to| seconds_of_day > to))
            })
            .collect();
        print_check(&packets, &names);
        return;
    }

    let opcode_of = |name: &str| {
        names
            .iter()
            .find(|((from_server, _), info)| *from_server && info.name == name)
            .map(|((_, opcode), _)| *opcode)
    };
    let combat_opcodes = CombatOpcodes {
        action_effect: opcode_of("ActionEffect1"),
        spawn_npc: opcode_of("SpawnNpc"),
        update_hp: opcode_of("UpdateHpMpTp"),
        actor_cast: opcode_of("ActorCast"),
        class_info: opcode_of("UpdateClassInfo"),
        actor_control: opcode_of("ActorControl"),
        actor_control_self: opcode_of("ActorControlSelf"),
        loot_message: opcode_of("LootMessage"),
        hunting_log_category: opcode_of("HuntingLogCategory"),
    };

    if let Mode::Events | Mode::Full = options.mode {
        let full = matches!(options.mode, Mode::Full);
        for packet in &packets {
            let seconds_of_day = seconds_of_day(packet.timestamp_ms, options.utc_offset_hours);
            if !options.actors.is_empty()
                && !options.actors.contains(&packet.source_actor)
                && !options.actors.contains(&packet.target_actor)
            {
                continue;
            }
            if options.from.is_some_and(|from| seconds_of_day < from)
                || options.to.is_some_and(|to| seconds_of_day > to)
            {
                continue;
            }
            let name = names
                .get(&(packet.from_server, packet.opcode))
                .map(|name| name.name.as_str());
            let line = full
                .then(|| describe_combat_packet(packet, &combat_opcodes))
                .flatten()
                .or_else(|| name.and_then(|name| describe_event_packet(packet, name)))
                .or_else(|| {
                    options
                        .all
                        .then(|| describe_raw_packet(packet, name, options.max_size))
                        .flatten()
                });
            if let Some(line) = line {
                println!(
                    "{} {line}",
                    format_time(packet.timestamp_ms, options.utc_offset_hours)
                );
            }
        }
        return;
    }

    if let Mode::Combat = options.mode {
        for packet in &packets {
            let seconds_of_day = seconds_of_day(packet.timestamp_ms, options.utc_offset_hours);
            if !options.actors.is_empty()
                && !options.actors.contains(&packet.source_actor)
                && !options.actors.contains(&packet.target_actor)
            {
                continue;
            }
            if options.from.is_some_and(|from| seconds_of_day < from)
                || options.to.is_some_and(|to| seconds_of_day > to)
            {
                continue;
            }
            if let Some(line) = describe_combat_packet(packet, &combat_opcodes) {
                println!(
                    "{} {line}",
                    format_time(packet.timestamp_ms, options.utc_offset_hours)
                );
            }
        }
        return;
    }

    let mut shown = 0;
    for packet in &packets {
        let seconds_of_day = seconds_of_day(packet.timestamp_ms, options.utc_offset_hours);
        if !options.actors.is_empty()
            && !options.actors.contains(&packet.source_actor)
            && !options.actors.contains(&packet.target_actor)
        {
            continue;
        }
        if options.from.is_some_and(|from| seconds_of_day < from)
            || options.to.is_some_and(|to| seconds_of_day > to)
        {
            continue;
        }

        let show_bytes = match &options.mode {
            Mode::Summary => false,
            Mode::Check | Mode::Combat | Mode::Events | Mode::Full => unreachable!(),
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
        .ok_or("Missing the mode (summary, find, opcode, combat, events, full or check).")?;

    let mut positional = Vec::new();
    let mut from = None;
    let mut to = None;
    let mut utc_offset_hours = 0;
    let mut opcodes_path = "resources/data/opcodes.yml".to_string();
    let mut actors = Vec::new();
    let mut all = false;
    let mut max_size = 64;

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
            "--all" => all = true,
            "--max-size" => {
                max_size = args
                    .next()
                    .ok_or("--max-size needs a number of bytes")?
                    .parse()
                    .map_err(|_| "--max-size must be a number of bytes")?
            }
            "--actor" => {
                let value = args.next().ok_or("--actor needs an actor id")?;
                let value = value.trim_start_matches("0x").trim_start_matches("0X");
                actors
                    .push(u32::from_str_radix(value, 16).map_err(|_| {
                        format!("Invalid actor id {value}, it must be hexadecimal")
                    })?);
            }
            _ => positional.push(arg),
        }
    }

    let mode = match mode_name.as_str() {
        "summary" => Mode::Summary,
        "check" => Mode::Check,
        "combat" => Mode::Combat,
        "events" => Mode::Events,
        "full" => Mode::Full,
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
        actors,
        all,
        max_size,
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

/// A packet as Kawari's opcodes.yml describes it.
struct OpcodeInfo {
    name: String,
    /// Size of the data after the IPC header.
    size: Option<u64>,
}

/// Returns Kawari's zone opcodes, keyed by (server to client, opcode).
fn load_opcode_names(path: &str) -> HashMap<(bool, u16), OpcodeInfo> {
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
                names.insert(
                    (from_server, opcode as u16),
                    OpcodeInfo {
                        name: name.to_string(),
                        size: entry.get("size").and_then(|x| x.as_u64()),
                    },
                );
            }
        }
    }
    names
}

fn print_packet(
    packet: &Packet,
    names: &HashMap<(bool, u16), OpcodeInfo>,
    utc_offset_hours: i64,
    show_bytes: bool,
) {
    let direction = if packet.from_server { "S->C" } else { "C->S" };
    let name = names
        .get(&(packet.from_server, packet.opcode))
        .map(|x| x.name.as_str())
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

    if show_bytes && looks_like_text(&packet.data) {
        println!("    (bytes not shown: the packet has text in it, like a name)");
    } else if show_bytes {
        for (i, chunk) in packet.data.chunks(16).enumerate() {
            let hex: Vec<String> = chunk.iter().map(|x| format!("{x:02X}")).collect();
            println!("    {:04X}: {}", i * 16, hex.join(" "));
        }
    }
}

/// Opcodes of the packets the combat mode decodes, looked up by name in opcodes.yml.
struct CombatOpcodes {
    action_effect: Option<u16>,
    spawn_npc: Option<u16>,
    update_hp: Option<u16>,
    actor_cast: Option<u16>,
    class_info: Option<u16>,
    actor_control: Option<u16>,
    actor_control_self: Option<u16>,
    loot_message: Option<u16>,
    hunting_log_category: Option<u16>,
}

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        data.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

fn read_f32(data: &[u8], offset: usize) -> Option<f32> {
    Some(f32::from_le_bytes(
        data.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

/// Describes one effect entry (8 bytes) of an ActionEffect.
fn describe_effect(entry: &[u8]) -> Option<String> {
    let value = u16::from_le_bytes([entry[6], entry[7]]) as u32;
    match entry[0] {
        0 => None,
        1 => Some("miss".to_string()),
        3 => {
            // Large values keep their high byte in the 5th parameter
            let amount = if entry[4] & 0x40 != 0 {
                value + ((entry[5] as u32) << 16)
            } else {
                value
            };
            let mut text = format!("damage {amount} (type {})", entry[2] & 0x0F);
            if entry[1] & 0x20 != 0 {
                text.push_str(" critical");
            }
            if entry[1] & 0x40 != 0 {
                text.push_str(" direct hit");
            }
            if entry[3] != 0 {
                text.push_str(&format!(" bonus {}%", entry[3]));
            }
            Some(text)
        }
        4 => Some(format!("heal {value}")),
        5 => Some(format!("blocked {value}")),
        6 => Some(format!("parried {value}")),
        0x0E | 0x0F => Some(format!("gain status {value}")),
        0x10 => Some(format!("lose status {value}")),
        0x1B => Some(format!("combo action {value}")),
        kind => Some(format!("effect {kind} value {value}")),
    }
}

/// Decodes the combat-related packets. Offsets are for game version 2026.11.25.
fn describe_combat_packet(packet: &Packet, opcodes: &CombatOpcodes) -> Option<String> {
    let data = &packet.data;
    let opcode = Some(packet.opcode);
    if !packet.from_server {
        return None;
    }

    if opcode == opcodes.action_effect {
        let action_id = read_u32(data, 8)?;
        let animation_lock = read_f32(data, 16)?;
        let target = read_u32(data, 112)?;
        let effects: Vec<String> = (0..8)
            .filter_map(|i| data.get(42 + i * 8..50 + i * 8))
            .filter_map(describe_effect)
            .collect();
        return Some(format!(
            "ACTION {:08X} -> {target:08X} action {action_id} (lock {animation_lock:.2}s): {}",
            packet.source_actor,
            if effects.is_empty() {
                "no effects".to_string()
            } else {
                effects.join(", ")
            }
        ));
    }
    if opcode == opcodes.spawn_npc {
        return Some(format!(
            "SPAWN  {:08X} base {} name {} level {} hp {}/{}",
            packet.source_actor,
            read_u32(data, 0x40)?,
            read_u32(data, 0x44)?,
            data.get(0x86)?,
            read_u32(data, 0x60)?,
            read_u32(data, 0x5C)?,
        ));
    }
    if opcode == opcodes.actor_cast {
        return Some(format!(
            "CAST   {:08X} -> {:08X} action {} cast time {:.2}s",
            packet.source_actor,
            read_u32(data, 12)?,
            read_u32(data, 4)?,
            read_f32(data, 8)?,
        ));
    }
    if opcode == opcodes.update_hp {
        return Some(format!(
            "HP     {:08X} {}",
            packet.source_actor,
            read_u32(data, 0)?
        ));
    }
    if opcode == opcodes.class_info {
        return Some(format!(
            "CLASS  classjob {} level {}",
            data.first()?,
            read_u16(data, 2)?
        ));
    }
    // "You defeat the ..." (category 6), sent by the enemy with the killer's id
    if opcode == opcodes.actor_control && read_u32(data, 0)? == 6 {
        return Some(format!(
            "DEFEAT {:08X} by {:08X}",
            packet.source_actor,
            read_u32(data, 4)?
        ));
    }
    // An item dropped by an enemy: kind, who gets it, item id, quantity
    if opcode == opcodes.loot_message {
        return Some(format!(
            "LOOT   {:08X} item {} x{} (kind {})",
            read_u32(data, 4)?,
            read_u32(data, 8)?,
            read_u32(data, 12)?,
            read_u32(data, 0)?
        ));
    }
    // Hunting log counts: rank, hunting log, kills per entry (4 targets each), flags
    if opcode == opcodes.hunting_log_category {
        let counts = data.get(6..46)?;
        let entries: Vec<String> = counts
            .chunks(4)
            .map(|c| format!("{}/{}/{}/{}", c[0], c[1], c[2], c[3]))
            .collect();
        return Some(format!(
            "HLOG   rank {} log {} kills [{}] flags {:016X} new {:08X}",
            data.get(4)?,
            data.get(5)?,
            entries.join(" "),
            u64::from_le_bytes(data.get(48..56)?.try_into().ok()?),
            read_u32(data, 56)?
        ));
    }
    if opcode == opcodes.actor_control_self {
        let line = match read_u32(data, 0)? {
            // Floating EXP message: classjob, amount, bonus percent, the enemy it came from
            7 => format!(
                "EXP    classjob {} amount {} bonus {} from {:08X}",
                read_u32(data, 4)?,
                read_u32(data, 8)?,
                read_u32(data, 12)?,
                read_u32(data, 16)?
            ),
            // Total EXP of the classjob afterwards
            43 => format!(
                "EXPSET classjob {} total {}",
                read_u32(data, 4)?,
                read_u32(data, 8)?
            ),
            // Kill chain: chain number, then the time to keep it going in hundredths of a second
            12 => format!(
                "CHAIN  params {} {} {} {}",
                read_u32(data, 4)?,
                read_u32(data, 8)?,
                read_u32(data, 12)?,
                read_u32(data, 16)?
            ),
            _ => return None,
        };
        return Some(line);
    }
    None
}

/// ActorControlSelf category retail sends all the time while moving (params 249 20 0 0).
const ACS_MOVEMENT_SPAM: u32 = 2364;

/// What some ActorControlSelf categories are, to read the output faster.
/// Only the ones seen in Kawari or in retail captures; "?" means it's a guess.
fn actor_control_self_label(category: u32) -> &'static str {
    match category {
        1 => " (combat state)",
        7 => " (EXP message)",
        12 => " (kill chain)",
        39 => " (dead fade out)",
        41 => " (unlock)",
        42 => " (before loot)",
        43 => " (set EXP)",
        257 | 260 | 521 => " (level up?)",
        511 | 512 => " (after item/level?)",
        517 => " (item registered?)",
        509 => " (aetheryte unlock)",
        542 => " (hunting log kill: entry, target, kills)",
        543 => " (hunting log entry complete: entry, kills needed)",
        541 | 544 => " (hunting log? Sapphire 3.x numbers)",
        2351..=2370 => " (FATE?)",
        _ => "",
    }
}

/// Formats an event handler id, naming quests (handler type 1) by their quest id.
fn format_handler(handler_id: u32) -> String {
    if handler_id >> 16 == 1 {
        format!("quest {} ({handler_id:08X})", handler_id & 0xFFFF)
    } else {
        format!("handler {handler_id:08X}")
    }
}

/// Reads `count` 32-bit parameters starting at `offset`.
fn read_params(data: &[u8], offset: usize, count: usize) -> String {
    let params: Vec<String> = (0..count)
        .filter_map(|i| read_u32(data, offset + i * 4))
        .map(|x| (x as i32).to_string())
        .collect();
    format!("[{}]", params.join(", "))
}

/// Decodes the event and quest packets, by their name in opcodes.yml. Offsets are for game version 2026.11.25.
fn describe_event_packet(packet: &Packet, name: &str) -> Option<String> {
    let data = &packet.data;
    let line = match (packet.from_server, name) {
        (true, "EventStart") => format!(
            "S EventStart    {} target {:08X} type {} flags {} arg {}",
            format_handler(read_u32(data, 8)?),
            read_u32(data, 0)?,
            data.get(12)?,
            data.get(13)?,
            read_u32(data, 16)?
        ),
        (true, name) if name.starts_with("EventScene") => {
            let count = *data.get(24)? as usize;
            format!(
                "S {name:<14} {} scene {} flags {:08X} unk {} params {}",
                format_handler(read_u32(data, 8)?),
                read_u16(data, 12)?,
                read_u32(data, 16)?,
                read_u32(data, 20)?,
                read_params(data, 28, count)
            )
        }
        (true, "EventFinish") => format!(
            "S EventFinish   {} type {} result {} arg {}",
            format_handler(read_u32(data, 0)?),
            data.get(4)?,
            data.get(5)?,
            read_u32(data, 8)?
        ),
        (true, "UpdateQuest") => {
            let variables: Vec<String> = data
                .get(14..20)?
                .iter()
                .map(|x| format!("{x:02X}"))
                .collect();
            format!(
                "S UpdateQuest   index {} quest {} sequence {} flags {} classjob {} variables {}",
                data.first()?,
                read_u16(data, 4)?,
                data.get(6)?,
                data.get(7)?,
                data.get(8)?,
                variables.join(" ")
            )
        }
        (true, "ZoneInit") => format!(
            "S ZoneInit      territory {} instance {} pop range {}",
            read_u16(data, 2)?,
            read_u16(data, 4)?,
            read_u32(data, 12)?
        ),
        // Category 3 is EventAction: the interaction bar (picking up quest items, etc.)
        (true, "ActorControl" | "ActorControlSelf" | "ActorControlTarget")
            if read_u32(data, 0)? == 3 =>
        {
            let target = if name == "ActorControlTarget" {
                format!(" target {:08X}", read_u32(data, 24)?)
            } else {
                String::new()
            };
            format!(
                "S EventAction   {name} actor {:08X} start {} id {}{target}",
                packet.source_actor,
                read_u32(data, 4)?,
                read_u32(data, 8)?
            )
        }
        (true, "ActorCast") => format!(
            "S ActorCast     actor {:08X} action {} type {} cast time {:.2}s target {:08X}",
            packet.source_actor,
            read_u32(data, 4)?,
            data.get(2)?,
            read_f32(data, 8)?,
            read_u32(data, 12)?
        ),
        (true, name) if name.starts_with("EventLogMessage") => {
            let count = (*data.get(8)? as usize).min(8);
            format!(
                "S LogMessage    {} message {} params {}",
                format_handler(read_u32(data, 0)?),
                read_u32(data, 4)?,
                read_params(data, 12, count)
            )
        }
        // Sent constantly while moving, it would bury everything else
        (true, "ActorControlSelf") if read_u32(data, 0)? == ACS_MOVEMENT_SPAM => return None,
        (true, "ActorControlSelf") => format!(
            "S ActorControlSelf actor {:08X} category {}{} params {} {} {} {}",
            packet.source_actor,
            read_u32(data, 0)?,
            actor_control_self_label(read_u32(data, 0)?),
            read_u32(data, 4)?,
            read_u32(data, 8)?,
            read_u32(data, 12)?,
            read_u32(data, 16)?
        ),
        (true, "AcceptQuest") => format!("S AcceptQuest   quest {}", read_u32(data, 0)?),
        (true, "FinishQuest") => format!("S FinishQuest   quest {}", read_u32(data, 0)?),
        (true, "QuestNotice" | "QuestNotice4") => format!(
            "S {name:<13} {} notice {} values {}",
            format_handler(read_u32(data, 0)?),
            data.get(4)?,
            read_params(
                data,
                8,
                (*data.get(5)? as usize).min(if name == "QuestNotice" { 2 } else { 4 })
            )
        ),
        (false, "StartTalkEvent") => format!(
            "C StartTalk     {} actor {:08X}",
            format_handler(read_u32(data, 8)?),
            read_u32(data, 0)?
        ),
        (false, name)
            if name.starts_with("EventReturnHandler") || name.starts_with("EventYieldHandler") =>
        {
            let count = *data.get(7)? as usize;
            format!(
                "C {:<14} {} scene {} {} {} results {}",
                if name.starts_with("EventReturn") {
                    "EventReturn"
                } else {
                    "EventYield"
                },
                format_handler(read_u32(data, 0)?),
                read_u16(data, 4)?,
                if name.starts_with("EventReturn") {
                    "error"
                } else {
                    "yield"
                },
                data.get(6)?,
                read_params(data, 8, count)
            )
        }
        (false, "StartWalkInEvent") => format!(
            "C StartWalkIn   {} arg {}",
            format_handler(read_u32(data, 4)?),
            read_u32(data, 0)?
        ),
        (false, "EnterTerritoryEvent") => {
            format!("C EnterTerritory {}", format_handler(read_u32(data, 0)?))
        }
        _ => return None,
    };
    Some(line)
}

/// A small server packet in hex, for `events --all`. Skips anything that may carry names or chat text.
fn describe_raw_packet(packet: &Packet, name: Option<&str>, max_size: usize) -> Option<String> {
    if !packet.from_server || packet.data.len() > max_size {
        return None;
    }
    if let Some(name) = name {
        let lower = name.to_lowercase();
        // Movement is most of a capture and tells nothing here
        if ["ActorMove", "ActorSetPos", "PingSyncReply"].contains(&name) {
            return None;
        }
        if [
            "chat",
            "spawn",
            "name",
            "party",
            "linkshell",
            "friend",
            "social",
            "mail",
            "search",
        ]
        .iter()
        .any(|word| lower.contains(word))
        {
            return None;
        }
    }
    // Names (characters, worlds...) can be in packets Kawari doesn't know yet
    if looks_like_text(&packet.data) {
        return None;
    }
    let hex: Vec<String> = packet.data.iter().map(|x| format!("{x:02X}")).collect();
    Some(format!(
        "S {:<14} opcode {} actor {:08X} data {}",
        name.unwrap_or("?"),
        packet.opcode,
        packet.source_actor,
        hex.join(" ")
    ))
}

/// Whether the packet has a run of 4 or more letters, which is most likely text like a name.
fn looks_like_text(data: &[u8]) -> bool {
    data.split(|byte| !byte.is_ascii_alphabetic())
        .any(|run| run.len() >= 4)
}

/// What the capture shows for one opcode in one direction.
#[derive(Default)]
struct SeenOpcode {
    count: usize,
    sizes: std::collections::BTreeSet<usize>,
}

/// Groups the capture's packets by direction and opcode.
fn collect_seen(packets: &[&Packet]) -> std::collections::BTreeMap<(bool, u16), SeenOpcode> {
    let mut seen: std::collections::BTreeMap<(bool, u16), SeenOpcode> = Default::default();
    for packet in packets {
        let entry = seen.entry((packet.from_server, packet.opcode)).or_default();
        entry.count += 1;
        entry.sizes.insert(packet.data.len());
    }
    seen
}

fn format_sizes(sizes: &std::collections::BTreeSet<usize>) -> String {
    sizes
        .iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join("/")
}

/// Prints how the capture's opcodes compare with Kawari's.
fn print_check(packets: &[&Packet], names: &HashMap<(bool, u16), OpcodeInfo>) {
    let seen = collect_seen(packets);
    let direction = |from_server: bool| if from_server { "S->C" } else { "C->S" };

    let mut matching = Vec::new();
    let mut wrong_size = Vec::new();
    let mut unknown = Vec::new();
    for ((from_server, opcode), info) in &seen {
        match names.get(&(*from_server, *opcode)) {
            Some(kawari) => {
                let size_ok = kawari
                    .size
                    .is_none_or(|size| info.sizes.iter().all(|x| *x as u64 == size));
                if size_ok {
                    matching.push((*from_server, *opcode, kawari, info));
                } else {
                    wrong_size.push((*from_server, *opcode, kawari, info));
                }
            }
            None => unknown.push((*from_server, *opcode, info)),
        }
    }

    println!(
        "== Size differs from Kawari ({}): wrong opcode, or the struct changed",
        wrong_size.len()
    );
    for (from_server, opcode, kawari, info) in &wrong_size {
        println!(
            "  {} opcode {opcode:5} {:<32} capture {:>12} bytes, Kawari {:>5}  ({} packets)",
            direction(*from_server),
            kawari.name,
            format_sizes(&info.sizes),
            kawari.size.map(|x| x.to_string()).unwrap_or_default(),
            info.count
        );
    }

    println!();
    println!(
        "== Not in Kawari ({}): with Kawari packets of the same size that the capture never shows",
        unknown.len()
    );
    for (from_server, opcode, info) in &unknown {
        // Kawari packets with the same direction and size, whose opcode doesn't appear in the capture.
        // If Kawari has the wrong opcode for a packet, it's likely one of these.
        let candidates: Vec<&str> = names
            .iter()
            .filter(|((kawari_from_server, kawari_opcode), kawari)| {
                *kawari_from_server == *from_server
                    && !seen.contains_key(&(*kawari_from_server, *kawari_opcode))
                    && kawari
                        .size
                        .is_some_and(|size| info.sizes.iter().any(|x| *x as u64 == size))
            })
            .map(|(_, kawari)| kawari.name.as_str())
            .collect();
        let mut candidates = candidates;
        candidates.sort();
        println!(
            "  {} opcode {opcode:5} {:>12} bytes ({} packets){}",
            direction(*from_server),
            format_sizes(&info.sizes),
            info.count,
            if candidates.is_empty() {
                String::new()
            } else {
                format!("  maybe: {}", candidates.join(", "))
            }
        );
    }

    println!();
    println!("== Matching Kawari ({})", matching.len());
    for (from_server, opcode, kawari, info) in &matching {
        println!(
            "  {} opcode {opcode:5} {:<32} {:>12} bytes ({} packets)",
            direction(*from_server),
            kawari.name,
            format_sizes(&info.sizes),
            info.count
        );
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

    #[test]
    fn text_is_detected() {
        assert!(looks_like_text(b"\xFF\xFFSomeName\0\0"));
        assert!(!looks_like_text(&[0x00, 0x02, 0x41, 0x42, 0x00, 0x43]));
    }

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
    fn checks_opcodes_against_kawari() {
        let packet = |from_server, opcode, size| Packet {
            timestamp_ms: 0,
            from_server,
            opcode,
            source_actor: 0,
            target_actor: 0,
            data: vec![0; size],
        };
        let packets = [packet(true, 1, 8), packet(true, 1, 8), packet(false, 2, 16)];
        let packets: Vec<&Packet> = packets.iter().collect();
        let seen = collect_seen(&packets);
        assert_eq!(seen[&(true, 1)].count, 2);
        assert_eq!(format_sizes(&seen[&(true, 1)].sizes), "8");
        assert_eq!(seen[&(false, 2)].count, 1);
    }

    #[test]
    fn describes_combat_packets() {
        let opcodes = CombatOpcodes {
            action_effect: Some(842),
            spawn_npc: Some(300),
            update_hp: Some(525),
            actor_cast: Some(804),
            class_info: Some(488),
            actor_control: Some(373),
            actor_control_self: Some(846),
            loot_message: Some(773),
            hunting_log_category: Some(898),
        };
        // A Little Ladybug's skill from a retail capture: 4 damage plus a combo effect
        let mut data = vec![0u8; 124];
        data[8..12].copy_from_slice(&370u32.to_le_bytes());
        data[42..50].copy_from_slice(&[0x03, 0x00, 0x73, 0x00, 0x00, 0x00, 0x04, 0x00]);
        data[50..58].copy_from_slice(&[0x1B, 0x00, 0x00, 0x00, 0x00, 0x80, 0x72, 0x01]);
        data[112..116].copy_from_slice(&0x10124D79u32.to_le_bytes());
        let packet = Packet {
            timestamp_ms: 0,
            from_server: true,
            opcode: 842,
            source_actor: 0x40003F3A,
            target_actor: 0x10124D79,
            data,
        };
        assert_eq!(
            describe_combat_packet(&packet, &opcodes).unwrap(),
            "ACTION 40003F3A -> 10124D79 action 370 (lock 0.00s): damage 4 (type 3), combo action 370"
        );
    }

    #[test]
    fn describes_quest_updates() {
        // Way of the Marauder's counters from a retail capture
        let mut data = vec![0u8; 24];
        data[4..20].copy_from_slice(&[
            0x37, 0x01, 0x02, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x23, 0x13, 0, 0, 0, 0,
        ]);
        let packet = Packet {
            timestamp_ms: 0,
            from_server: true,
            opcode: 546,
            source_actor: 0,
            target_actor: 0,
            data,
        };
        assert_eq!(
            describe_event_packet(&packet, "UpdateQuest").unwrap(),
            "S UpdateQuest   index 0 quest 311 sequence 2 flags 0 classjob 3 variables 23 13 00 00 00 00"
        );
        assert_eq!(format_handler(0x00010137), "quest 311 (00010137)");
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_time("01:02:03").unwrap(), 3723);
        assert_eq!(format_time(3_723_456, 0), "01:02:03.456");
        assert_eq!(format_time(3_723_456, -2), "23:02:03.456");
    }
}
