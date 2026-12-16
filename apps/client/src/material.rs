use image::{ImageFormat, ImageReader, RgbaImage};
use std::io::{Cursor, Read, Seek};
use std::path::PathBuf;
use zip::ZipArchive;

type Error = Box<dyn std::error::Error>;

fn entry<R: Read + Seek>(zip: &mut ZipArchive<R>, path: &str, max: u64) -> Result<Vec<u8>, Error> {
    let file = zip.by_name(path)?;
    if !file.is_file() || file.is_symlink() || file.size() > max || file.compressed_size() > max {
        return Err("unsupported archive member".into());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err("oversized entry".into());
    }
    Ok(bytes)
}

fn valid(name: &str) -> bool {
    (1..=96).contains(&name.len())
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

fn decode<R: Read + Seek>(archive: R, name: &str) -> Result<RgbaImage, Error> {
    if !valid(name) {
        return Err("invalid model id".into());
    }
    let mut zip = ZipArchive::new(archive)?;
    if zip.len() > 50000 {
        return Err("too many entries".into());
    }
    let model = entry(
        &mut zip,
        &format!("assets/minecraft/models/block/{name}.json"),
        65536,
    )?;
    let json: serde_json::Value = serde_json::from_slice(&model)?;
    if !matches!(
        json["parent"].as_str(),
        Some("minecraft:block/cube_all" | "block/cube_all")
    ) || json.get("elements").is_some()
    {
        return Err("only cube_all models supported".into());
    }
    let id = json["textures"]["all"]
        .as_str()
        .ok_or("missing all texture")?;
    let id = id
        .strip_prefix("minecraft:")
        .unwrap_or(id)
        .strip_prefix("block/")
        .filter(|n| valid(n))
        .ok_or("invalid texture id")?;
    let data = entry(
        &mut zip,
        &format!("assets/minecraft/textures/block/{id}.png"),
        1024 * 1024,
    )?;
    let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(256);
    limits.max_image_height = Some(256);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode()?.into_rgba8();
    if image.width() != image.height() || image.pixels().any(|p| p[3] != 255) {
        return Err("only square opaque textures supported".into());
    }
    Ok(image)
}

pub fn local(name: &str) -> Result<RgbaImage, Error> {
    let root = PathBuf::from(std::env::var_os("APPDATA").ok_or("missing APPDATA")?)
        .join(".minecraft/versions/1.20.1")
        .canonicalize()?;
    let path = root.join("1.20.1.jar").canonicalize()?;
    let meta = path.metadata()?;
    if !path.starts_with(&root) || !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err("invalid local archive".into());
    }
    decode(std::io::BufReader::new(std::fs::File::open(path)?), name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn fixture(id: &str, size: u32) -> Cursor<Vec<u8>> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        archive
            .start_file("assets/minecraft/models/block/example.json", opt)
            .unwrap();
        let data = serde_json::json!({"parent":"block/cube_all","textures":{"all":id}});
        archive.write_all(data.to_string().as_bytes()).unwrap();
        archive
            .start_file("assets/minecraft/textures/block/sample.png", opt)
            .unwrap();
        let mut png = Cursor::new(Vec::new());
        RgbaImage::from_pixel(size, size, image::Rgba([1, 2, 3, 255]))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        archive.write_all(&png.into_inner()).unwrap();
        archive.finish().unwrap()
    }
    #[test]
    fn bounded_model_and_png() {
        let img = decode(fixture("minecraft:block/sample", 16), "example").unwrap();
        assert_eq!(img.get_pixel(1, 1).0, [1, 2, 3, 255]);
        assert!(decode(fixture("block/../sample", 1), "example").is_err());
        assert!(decode(fixture("block/sample", 257), "example").is_err());
        assert!(decode(fixture("block/sample", 1), "../example").is_err());
        assert!(decode(Cursor::new(b"bad"), "example").is_err());
    }
}
