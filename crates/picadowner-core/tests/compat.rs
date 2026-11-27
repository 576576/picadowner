use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use picadowner_core::config::{ConfigStore, ThemePref};
use picadowner_core::context::AppPaths;
use picadowner_core::types::Comic;

fn temp_data_dir() -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("picadowner-test-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn old_config_without_theme_mode_gets_system_default() {
    let data_dir = temp_data_dir();
    let paths = AppPaths {
        data_dir: data_dir.clone(),
    };

    // 第一次加载会生成一份完整配置并落盘。
    let store = ConfigStore::load(&paths).unwrap();
    let config = store.get();
    let mut value = serde_json::to_value(&config).unwrap();
    let object = value.as_object_mut().unwrap();
    object.remove("themeMode");
    fs::write(paths.config_path(), serde_json::to_string_pretty(&value).unwrap()).unwrap();

    // 模拟旧版本升级：缺 themeMode 时不应整体重置配置。
    let loaded = ConfigStore::load(&paths).unwrap().get();
    assert_eq!(loaded.theme_mode, ThemePref::System);
    assert_eq!(loaded.download_dir, config.download_dir);
    assert_eq!(loaded.dir_fmt, config.dir_fmt);
}

#[test]
fn config_changes_survive_reload() {
    let data_dir = temp_data_dir();
    let paths = AppPaths {
        data_dir: data_dir.clone(),
    };
    let store = ConfigStore::load(&paths).unwrap();

    let mut config = store.get();
    config.chapter_concurrency = 7;
    config.img_concurrency = 33;
    config.dir_fmt = "自定义/{comic_title}/{order} {chapter_title}".to_string();
    config.theme_mode = ThemePref::Dark;
    store.replace(config.clone());
    store.save().unwrap();

    let reloaded = ConfigStore::load(&paths).unwrap().get();
    assert_eq!(reloaded.chapter_concurrency, 7);
    assert_eq!(reloaded.img_concurrency, 33);
    assert_eq!(reloaded.dir_fmt, config.dir_fmt);
    assert_eq!(reloaded.theme_mode, ThemePref::Dark);
}

#[test]
fn comic_metadata_keeps_camel_case_fields() {
    let mut comic = Comic::default();
    comic.id = "abc".to_string();
    comic.title = "测试漫画".to_string();

    let value = serde_json::to_value(&comic).unwrap();
    assert!(value.get("chapterInfos").is_some());
    assert!(value.get("pagesCount").is_some());
    assert!(value.get("isDownloaded").is_none());

    let round_trip: Comic = serde_json::from_value(value).unwrap();
    assert_eq!(round_trip.id, "abc");
    assert_eq!(round_trip.title, "测试漫画");
}
