use anyhow::{Context, Result, ensure};
use patch_catalog::Message;
use serde::Deserialize;

#[derive(Deserialize)]
struct Record {
    id: usize,
    /// Absent for messages added after the vanilla script.
    rom_offset: Option<String>,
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
