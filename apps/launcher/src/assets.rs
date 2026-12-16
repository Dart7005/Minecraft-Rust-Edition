use super::Error;
use serde::{de::DeserializeOwned, Deserialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::Path;

#[derive(Deserialize)]
struct Version {
    id: String,
    #[serde(rename = "assetIndex")]
    index: Index,
}

#[derive(Deserialize)]
struct Index {
    id: String,
}

#[derive(Deserialize)]
struct Objects {
    objects: BTreeMap<String, Entry>,
}

#[derive(Deserialize)]
struct Entry {
    hash: String,
    size: u64,
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let mut bytes = Vec::new();
    let limit = 16 * 1024 * 1024;
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err("Слишком большой индекс".into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

/// Build a local reference catalog. No object names are used as output paths.
pub fn catalog(source: &Path, destination: &Path) -> Result<String, Error> {
    let version: Version = read_json(&source.join("versions/1.20.1/1.20.1.json"))?;
    let id = version.index.id;
    if version.id != "1.20.1" || id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Неизвестный индекс версии".into());
    }
    let assets = source.join("assets");
    let index: Objects = read_json(&assets.join(format!("indexes/{id}.json")))?;
    let objects = assets.join("objects").canonicalize()?;
    let mut references = BTreeMap::new();
    let mut missing = 0;
    for (name, entry) in index.objects {
        let hash = entry.hash;
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Некорректный идентификатор ресурса".into());
        }
        let path = objects.join(&hash[..2]).join(&hash);
        if !path.try_exists()? {
            missing += 1;
            continue;
        }
        let path = path.canonicalize()?;
        let info = path.metadata()?;
        if !path.starts_with(&objects) || !info.is_file() || info.len() != entry.size {
            missing += 1;
            continue;
        }
        references.insert(name, path);
    }
    if references.is_empty() {
        return Err("Нет доступных объектов".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(destination)?;
    serde_json::to_writer(&mut tmp, &references)?;
    tmp.as_file().sync_all()?;
    tmp.persist(destination.join("catalog-1.20.1.json"))?;
    Ok(format!(
        "Ссылок: {} · Пропущено: {missing}",
        references.len()
    ))
}

#[test]
fn invalid_index_cannot_replace_catalog() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for dir in ["versions/1.20.1", "assets/indexes", "assets/objects/aa"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(
        root.join("versions/1.20.1/1.20.1.json"),
        r#"{"id":"1.20.1","assetIndex":{"id":"5"}}"#,
    )
    .unwrap();
    let hash = "a".repeat(40);
    fs::write(root.join("assets/objects/aa").join(&hash), b"abc").unwrap();
    let index = root.join("assets/indexes/5.json");
    let output = root.join("catalog-1.20.1.json");
    for key in [hash.as_str(), "../bad"] {
        let data = serde_json::json!({"objects":{"sample":{"hash":key,"size":3}}});
        fs::write(&index, data.to_string()).unwrap();
        assert_eq!(catalog(root, root).is_ok(), key == hash);
    }
    let saved: BTreeMap<String, String> = read_json(&output).unwrap();
    assert!(saved["sample"].ends_with(&hash));
}
