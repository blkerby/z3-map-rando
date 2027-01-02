use seed_data::SettingsMode;
use serde_json::json;
use std::fs::File;

#[test]
fn validate_builtin_presets() -> anyhow::Result<()> {
    let context = preset_catalog::decode_catalog(File::open("tools/catalogs/preset_catalog.bin")?)?;
    for root in &context.root {
        let mut document = json!({
            "preset": root.id,
        });
        let report = context.process_generation_settings(&document, SettingsMode::Strict, "")?;
        assert!(
            report.notices.is_empty(),
            "{}: {:?}",
            root.id,
            report.notices
        );
        assert!(report.errors.is_empty(), "{}: {:?}", root.id, report.errors);
        assert_eq!(
            serde_json::to_value(report.finish_processing()?.values)?,
            serde_json::to_value(&root.settings)?
        );
        for skill in &context.skill {
            document["skill"] = json!({"preset": skill.id});
            let report =
                context.process_generation_settings(&document, SettingsMode::Strict, "")?;
            assert!(
                report.notices.is_empty(),
                "{}/{}: {:?}",
                root.id,
                skill.id,
                report.notices
            );
            assert!(
                report.errors.is_empty(),
                "{}/{}: {:?}",
                root.id,
                skill.id,
                report.errors
            );
            let mut expected = root.settings.clone();
            expected.skill = skill.settings.clone();
            assert_eq!(
                serde_json::to_value(report.finish_processing()?.values)?,
                serde_json::to_value(expected)?
            );
        }
    }
    Ok(())
}
