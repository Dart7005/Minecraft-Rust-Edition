#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;

use eframe::egui::{self, Color32, RichText};
use native_core::Core;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::{env, fs, thread};

type Error = Box<dyn std::error::Error>;

#[derive(Default, Serialize, Deserialize)]
struct Profile {
    #[serde(default)]
    model: String,
    name: String,
    workers: usize,
}

fn prepare(root: &Path) -> io::Result<()> {
    for dir in [
        "assets",
        "saves",
        "mods",
        "resourcepacks",
        "shaderpacks",
        "profiles",
        "config",
        "logs",
    ] {
        fs::create_dir_all(root.join(dir))?;
    }
    Ok(())
}

fn save(root: &Path, profiles: &[Profile]) -> Result<(), Error> {
    let dir = root.join("profiles");
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer_pretty(&mut tmp, profiles)?;
    tmp.as_file().sync_all()?;
    tmp.persist(dir.join("local.json"))?;
    Ok(())
}

fn load(root: &Path) -> Result<Vec<Profile>, Error> {
    let path = root.join("profiles/local.json");
    if !path.try_exists()? {
        let profiles = vec![Profile {
            model: String::new(),
            name: "Основной".into(),
            workers: 0,
        }];
        save(root, &profiles)?;
        return Ok(profiles);
    }
    let profiles: Vec<Profile> = serde_json::from_slice(&fs::read(path)?)?;
    if profiles.is_empty() {
        return Err("Пустой список профилей".into());
    }
    Ok(profiles)
}

fn integrity(exe: &Path) -> Result<String, Error> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(exe)?, &mut hash)?;
    let actual = format!("{:x}", hash.finalize());
    let sidecar = exe.with_extension("sha256");
    if !sidecar.try_exists()? {
        return Ok(format!("Нет контрольной суммы · SHA-256 {actual}"));
    }
    if fs::read_to_string(sidecar)?.trim() != actual {
        return Err("SHA-256 не совпадает. Переустановите лаунчер.".into());
    }
    Ok(format!("SHA-256 совпадает · {actual}"))
}

fn benchmark(limit: usize) -> String {
    match Core::new(limit) {
        Ok(core) => {
            let (time, sum) = core.measure(32768);
            format!("{} потоков · {:.2?} · {sum:016x}", core.workers(), time)
        }
        Err(e) => e.to_string(),
    }
}

fn adapters() -> String {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN | wgpu::Backends::DX12,
        ..Default::default()
    });
    let mut names = Vec::new();
    for adapter in instance.enumerate_adapters(wgpu::Backends::VULKAN | wgpu::Backends::DX12) {
        let info = adapter.get_info();
        let compute = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::COMPUTE_SHADERS);
        names.push(format!(
            "{} · {:?} · {:?} · Compute: {compute}",
            info.name, info.backend, info.device_type
        ));
    }
    if names.is_empty() {
        return "Vulkan / DX12 недоступны".into();
    }
    names.join("\n")
}

fn start_client(limit: usize, model: &str, smoke: bool) -> Result<std::process::Child, Error> {
    let dir = env::current_exe()?
        .parent()
        .ok_or("Missing launcher directory")?
        .to_owned();
    let client = dir.join("engine/MinecraftRust.exe");
    if !client.with_extension("sha256").is_file() {
        return Err("Нет контрольной суммы клиента".into());
    }
    integrity(&client)?;
    let mut command = std::process::Command::new(&client);
    command
        .current_dir(&dir)
        .env("MRE_MODEL", model)
        .env("MRE_WORKERS", limit.to_string());
    if smoke {
        command.arg("--smoke-test");
    }
    Ok(command.spawn()?)
}

struct Launcher {
    client: Option<std::process::Child>,
    ui_test: bool,
    gpu: String,
    root: PathBuf,
    profiles: Vec<Profile>,
    page: usize,
    hardware: String,
    checksum: String,
    status: String,
    job: Option<thread::JoinHandle<String>>,
}

impl Launcher {
    fn record(&mut self, message: String) {
        self.status = message;
        let result = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.root.join("logs/launcher.log"))
            .and_then(|mut f| writeln!(f, "{}", self.status));
        if let Err(e) = result {
            self.status.push_str(&format!(" · Ошибка журнала: {e}"));
        }
    }
}

impl eframe::App for Launcher {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let green = Color32::from_rgb(103, 226, 158);
        let pages = [
            "Обзор",
            "Профили",
            "Производительность",
            "Диагностика",
            "Ресурсы",
        ];
        if self.job.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self.job.take().unwrap().join();
            self.record(result.unwrap_or_else(|_| "Ошибка потока".into()));
        }
        egui::SidePanel::left("menu")
            .resizable(false)
            .exact_width(195.0)
            .show(ctx, |ui| {
                ui.add_space(28.0);
                ui.heading(RichText::new("RUST  /  01").color(green));
                ui.label("Minecraft Rust Launcher");
                ui.add_space(36.0);
                for (i, title) in pages.iter().enumerate() {
                    ui.selectable_value(&mut self.page, i, *title);
                    ui.add_space(10.0);
                }
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(28.0);
            ui.heading(RichText::new(pages[self.page]).size(28.0));
            ui.add_space(24.0);
            match self.page {
                0 => {
                    ui.colored_label(green, "ЛАУНЧЕР  0.2.0   /   ALPHA");
                    ui.add_space(12.0);
                    ui.heading(&self.profiles[0].name);
                    ui.label(&self.hardware);
                    ui.add_space(22.0);
                    ui.label("Terraces  /  Тестовая сцена");
                    if ui
                        .add_enabled(self.client.is_none(), egui::Button::new("Запустить клиент"))
                        .clicked()
                    {
                        match start_client(self.profiles[0].workers,&self.profiles[0].model, false) {
                            Ok(child) => {
                                self.client = Some(child);
                                self.record("Клиент запущен".into())
                            }
                            Err(e) => self.record(e.to_string()),
                        }
                    }
                    ui.weak("ЛКМ — захват мыши · WASD · Пробел — прыжок · Esc — выход");
                    if ui.button("Перейти к тесту CPU").clicked() {
                        self.page = 2;
                    }
                    ui.add_space(30.0);
                    ui.weak("Независимый проект. Не связан с Mojang или Microsoft.");
                }
                1 => {
                    egui::ComboBox::from_label("Активный профиль")
                        .selected_text(&self.profiles[0].name)
                        .show_ui(ui, |ui| {
                            for i in 0..self.profiles.len() {
                                if ui
                                    .selectable_label(i == 0, &self.profiles[i].name)
                                    .clicked()
                                {
                                    self.profiles.swap(0, i);
                                }
                            }
                        });
                    ui.text_edit_singleline(&mut self.profiles[0].name);
                    if ui.button("Новый профиль").clicked() {
                        self.profiles.insert(
                            0,
                            Profile {model:String::new(),name: "Новый".into(),
                                workers: 0,
                            },
                        );
                    }
                    if self.profiles.len() > 1 && ui.button("Убрать из списка").clicked()
                    {
                        self.profiles.remove(0);
                    }
                }
                2 => {
                    ui.label(&self.hardware);
                    let max = thread::available_parallelism().map_or(1, usize::from);
                    ui.add(
                        egui::Slider::new(&mut self.profiles[0].workers, 0..=max).text("потоков"),
                    );
                    ui.label("0 — автоматически. Тест выполняет 32 768 вычислительных задач.");
                    if self.job.is_none() {
                        if ui.button("Запустить тест CPU").clicked() {
                            let limit = self.profiles[0].workers;
                            self.job = Some(thread::spawn(move || benchmark(limit)));
                        }
                    } else {
                        ui.spinner();
                    }
                }
                4 => {
                    ui.label("Локальная установка 1.20.1 · %APPDATA%\\.minecraft");
                    ui.label("Индексируются ссылки на доступные файлы по размеру и имени.");
                    ui.label("Модель дорожки · cube_all · имя без пути и расширения");
                    ui.text_edit_singleline(&mut self.profiles[0].model);
                    ui.weak("Пустое поле оставляет стандартный материал. Чтение локального JAR без распаковки на диск.");
                    if self.job.is_none() {
                        if ui.button("Импортировать индекс ресурсов").clicked()
                        {
                            let parent = self.root.parent().unwrap_or(&self.root);
                            let source = parent.join(".minecraft");
                            let dest = self.root.join("assets");
                            self.job = Some(thread::spawn(move || {
                                assets::catalog(&source, &dest).unwrap_or_else(|e| e.to_string())
                            }));
                        }
                    } else {
                        ui.spinner();
                    }
                }
                _ => {
                    ui.label(&self.checksum);
                    ui.label(self.root.display().to_string());
                    ui.label(&self.gpu);
                    ui.label("VRAM · нет измерений");
                    ui.separator();
                    let logs =
                        fs::read_to_string(self.root.join("logs/launcher.log")).unwrap_or_default();
                    for line in logs.lines().rev().take(6) {
                        ui.monospace(line);
                    }
                }
            }
            ui.add_space(20.0);
            if matches!(self.page, 1 | 2 | 4) && ui.button("Сохранить профили").clicked()
            {
                let message = match save(&self.root, &self.profiles) {
                    Ok(()) => "Профили сохранены".into(),
                    Err(e) => e.to_string(),
                };
                self.record(message);
            }
            ui.separator();
            ui.colored_label(green, &self.status);
        });
        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(child) = &mut self.client {
            match child.try_wait() {
                Ok(None) => ctx.request_repaint_after(std::time::Duration::from_millis(500)),
                Ok(Some(status)) => {
                    self.client = None;
                    self.record(format!("Клиент завершён · {status}"));
                }
                Err(e) => {
                    self.client = None;
                    self.record(e.to_string());
                }
            }
        }
        if self.ui_test {
            if self.page + 1 == pages.len() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                self.page += 1;
                ctx.request_repaint();
            }
        }
    }
}

fn main() -> Result<(), Error> {
    let result = launch();
    if let Err(error) = &result {
        if let Some(dir) = env::var_os("APPDATA") {
            let logs = PathBuf::from(dir).join("MinecraftRust/logs");
            let _ = fs::create_dir_all(&logs);
            let _ = fs::write(logs.join("startup-error.txt"), format!("{error:?}"));
        }
    }
    result
}

fn launch() -> Result<(), Error> {
    let exe = env::current_exe()?;
    let checksum = integrity(&exe)?;
    if env::args_os().any(|a| a == "--client-test") {
        if !start_client(2, "", true)?.wait()?.success() {
            return Err("Client smoke test failed".into());
        }
        return Ok(());
    }
    if env::args_os().any(|a| a == "--self-test") {
        let tmp = tempfile::tempdir()?;
        prepare(tmp.path())?;
        let profiles = load(tmp.path())?;
        save(tmp.path(), &profiles)?;
        Core::new(0)?.measure(512);
        let _ = adapters();
        return Ok(());
    }
    let sandbox = if env::args_os().any(|a| a == "--ui-test") {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let root = match &sandbox {
        Some(dir) => dir.path().to_owned(),
        None => {
            PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA missing")?).join("MinecraftRust")
        }
    };
    prepare(&root)?;
    let profiles = load(&root)?;
    let core = Core::new(0)?;
    let hardware = format!(
        "{} ядер · {} логических · авто: {}",
        core.physical,
        core.logical,
        core.workers()
    );
    drop(core);
    let launcher = Launcher {
        client: None,
        ui_test: sandbox.is_some(),
        gpu: adapters(),
        root,
        profiles,
        hardware,
        checksum,
        page: 0,
        job: None,
        status: String::new(),
    };
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([850.0, 490.0])
            .with_min_inner_size([750.0, 460.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Minecraft Rust Launcher",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(launcher))
        }),
    )?;
    Ok(())
}

#[test]
fn profiles_survive_restart_and_corruption() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    prepare(dir).unwrap();
    let mut profiles = load(dir).unwrap();
    profiles[0].workers = 3;
    save(dir, &profiles).unwrap();
    assert_eq!(load(dir).unwrap()[0].workers, 3);
    fs::write(dir.join("profiles/local.json"), "[]").unwrap();
    assert!(load(dir).is_err());
}
