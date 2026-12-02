use anyhow::{Context, Result, bail, ensure};
use patch_catalog::{ENGLISH_GLYPHS, Message};
use serde::Deserialize;

#[derive(Deserialize)]
struct Record {
    id: usize,
    rom_offset: String,
    label: String,
    text: Option<String>,
}

pub(crate) fn encode_script() -> Result<Vec<Message>> {
    let records: Vec<Record> =
        serde_json::from_str(include_str!("../../../data/english_messages.json"))?;
    let mut messages = Vec::new();
    let mut end = 0xe7356;
    for (id, record) in records.into_iter().enumerate().rev() {
        ensure!(
            record.id == id,
            "out-of-order message {} ({})",
            record.id,
            record.label
        );
        let start = usize::from_str_radix(record.rom_offset.trim_start_matches("0x"), 16)?;
        let message = match record.text {
            Some(text) => Message::English(
                encode_message(&text)
                    .with_context(|| format!("message {id} ({})", record.label))?,
            ),
            None => Message::Original(start..end),
        };
        messages.push(message);
        end = start;
    }
    messages.reverse();
    Ok(messages)
}

pub(crate) fn encode_message(mut text: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(ch) = text.chars().next() {
        text = &text[ch.len_utf8()..];
        if ch == '{' {
            let (code, rest) = text.split_once('}').context("unterminated message code")?;
            text = rest;
            if let Some((name, value)) = code.split_once(':') {
                let arg = u8::from_str_radix(value, 16)
                    .with_context(|| format!("invalid parameter in {{{code}}}"))?;
                let prefix: &[u8] = match name {
                    "SPEED" => &[0xfc],
                    "WINDOW" => &[0xfe, 0x6b],
                    "VAR" => &[0xfe, 0x6c],
                    "POS" => &[0xfe, 0x6d],
                    "NOTEXT" => &[0xfe, 0x6e],
                    "COLOR" => &[0xfe, 0x77],
                    "PAUSE" => &[0xfe, 0x78],
                    "SOUND" => &[0xfe, 0x79],
                    _ => bail!("unknown code {{{code}}}"),
                };
                bytes.extend_from_slice(prefix);
                bytes.push(arg);
                continue;
            }
            let command: &[u8] = match code {
                "L1" => &[0xf7],
                "L2" => &[0xf8],
                "L3" => &[0xf9],
                "SCROLL" => &[0xf6],
                "WAIT" => &[0xfa],
                "CMD67" => &[0xfe, 0x67],
                "CHOICE" => &[0xfe, 0x68],
                "ITEMSELECT" => &[0xfe, 0x69],
                "LINK" => &[0xfe, 0x6a],
                "CHOICE3" => &[0xfe, 0x71],
                "CHOICE2" => &[0xfe, 0x72],
                "HEART_1/4" => &[0xe5, 0xe7],
                "HEART_2/4" => &[0xe6, 0xe7],
                "HEART_3/4" => &[0xe8, 0xe9],
                "HEART_4/4" => &[0xea, 0xeb],
                "GD2" => &[0xd2],
                "GD3" => &[0xd3],
                "GDD" => &[0xdd],
                "GDE" => &[0xde],
                "GDF" => &[0xdf],
                _ => bail!("unknown code {{{code}}}"),
            };
            bytes.extend_from_slice(command);
            continue;
        }
        let glyph = match ch {
            'A'..='Z' => u16::from(0xaa + (ch as u8 - b'A')),
            '0'..='9' => u16::from(0xa0 + (ch as u8 - b'0')),
            ' ' | '　' => 0xff,
            '▶' => 0xe4,
            '?' => 0xc6,
            '!' => 0xc7,
            ',' => 0xc8,
            '-' => 0xc9,
            '\'' => 0xd8,
            _ => {
                ENGLISH_GLYPHS
                    .iter()
                    .find(|(letter, _)| *letter == ch)
                    .with_context(|| format!("unknown character {ch:?}"))?
                    .1
            }
        };
        // messages.asm expands literal $EC–$F5 to the corresponding extended glyph.
        if glyph >= 0x100 && !(0x1ec..=0x1f5).contains(&glyph) {
            bytes.push(0xfd);
        }
        bytes.push(glyph as u8);
    }
    bytes.push(0xfb);
    Ok(bytes)
}
