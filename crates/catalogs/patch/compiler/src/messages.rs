use anyhow::{Context, Result, ensure};
use patch_catalog::Message;
use serde::Deserialize;
use source_data::z3_json_data::read_source;
use std::path::Path;

#[derive(Deserialize)]
struct Record {
    id: usize,
    /// Absent for messages added after the vanilla script.
    rom_offset: Option<String>,
    label: String,
    text: Option<String>,
}

pub(crate) fn encode_script(path: &Path) -> Result<Vec<Message>> {
    let records: Vec<Record> = read_source(path)?;
    let mut messages = Vec::new();
    let mut end = 0xe7356;
    for (id, record) in records.into_iter().enumerate().rev() {
        ensure!(
            record.id == id,
            "out-of-order message {} ({})",
            record.id,
            record.label
        );
        let mut start = end;
        if let Some(offset) = &record.rom_offset {
            start = usize::from_str_radix(offset.trim_start_matches("0x"), 16)?;
        }
        let message = match record.text {
            Some(text) => Message::English(
                patch_catalog::encode_message(&text)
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

#[test]
fn check_message_line_widths() -> Result<()> {
    let records: Vec<Record> =
        serde_json::from_str(include_str!("../../../../../data/english_messages.json"))?;
    for record in records {
        let Some(text) = record.text else { continue };
        let mut line = 1;
        let mut width = 0;
        for part in text.split('{') {
            let (code, literal) = part.split_once('}').unwrap_or(("", part));
            match code {
                "L1" | "L2" | "L3" | "SCROLL" => {
                    line += 1;
                    width = 0;
                }
                "LINK" => width += 4,
                _ if code.starts_with("HEART_") => width += 2,
                _ if code.starts_with("VAR:") || code.starts_with("GD") => width += 1,
                _ => {}
            }
            width += literal.chars().count();
            ensure!(
                width <= 19,
                "message {} ({}), line {line} uses {width} cells (max 19)",
                record.id,
                record.label
            );
        }
    }
    Ok(())
}
