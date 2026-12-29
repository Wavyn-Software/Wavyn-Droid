//! The virtual machine Android runs in (QEMU, with the hypervisor of Windows): one hidden process, that ends with this one
//! whatever happens.

use crate::i18n::tr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use tokio::process::{Child, Command};
use windows::Wdk::Graphics::Direct3D::{
    D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL, D3DKMTSetProcessSchedulingPriorityClass,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_SET_INFORMATION,
};

use crate::server::paths;

/// In MB. With 1280, Android closed the app while its session was being started in the browser, and it was lost.
const MEMORY: u32 = 2048;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The streaming and the games go first: Android can be opened in the middle of one.
const BELOW_NORMAL_PRIORITY: u32 = 0x4000;

pub const DISKS: [&str; 2] = ["vda.qcow2", "vdb.qcow2"];
/// The memory of the firmware.
pub const VARIABLES: &str = "vars.fd";

/// %LOCALAPPDATA%\Wavyn-Droid\Android: `emulator` (QEMU), `adb`, `system` (Android ready to use, it never changes) and
/// `device` (what changes over it: the apps and their data).
///
/// QEMU works in it, with relative paths: it doesn't understand the ones with accents, like the name of a user.
pub fn directory() -> PathBuf {
    paths::local().join("Android")
}

fn program(name: &str) -> PathBuf {
    directory().join("emulator").join("bin").join(name)
}

pub fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}

/// Runs `qemu-img`, with the paths from `directory()`.
pub async fn image(arguments: &[&str]) -> anyhow::Result<()> {
    let output = command(&program("qemu-img.exe"))
        .current_dir(directory())
        .args(arguments)
        .output()
        .await?;
    anyhow::ensure!(
        output.status.success(),
        "{}",
        tr!(
            "droid.desktop.android.cantPrepare",
            error = String::from_utf8_lossy(&output.stderr).trim()
        )
    );
    Ok(())
}

/// Whether Android was already used: it has the apps and their data.
pub fn has_device() -> bool {
    let device = directory().join("device");
    DISKS.iter().all(|disk| device.join(disk).is_file())
}

/// Creates the disks of the device if there are none. Returns whether they are new.
pub async fn prepare() -> anyhow::Result<bool> {
    let (system, device) = (directory().join("system"), directory().join("device"));
    if has_device() {
        return Ok(false);
    }
    tokio::fs::create_dir_all(&device).await?;
    tokio::fs::copy(system.join(VARIABLES), device.join(VARIABLES)).await?;
    for disk in DISKS {
        let (base, new) = (format!("../system/{disk}"), format!("device/{disk}"));
        image(&[
            "create", "-q", "-f", "qcow2", "-F", "qcow2", "-b", &base, &new,
        ])
        .await?;
    }
    Ok(true)
}

/// The processes in it end when this one does, even if it crashes.
pub struct Job(HANDLE);

// A handle can be used from any thread
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> anyhow::Result<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(None, None)?);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )?;
            Ok(job)
        }
    }

    pub fn add(&self, child: &Child) -> anyhow::Result<()> {
        let handle = child
            .raw_handle()
            .context(tr!("droid.desktop.android.processEnded"))?;
        unsafe { AssignProcessToJobObject(self.0, HANDLE(handle))? };
        Ok(())
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Also in the graphics card: opening Android, or an app, asks a lot of it. Windows only takes it once the process has
/// started to use the card.
async fn give_way(id: u32) {
    let below = || unsafe {
        let access = PROCESS_SET_INFORMATION | PROCESS_QUERY_INFORMATION;
        let process = OpenProcess(access, false, id)?;
        let result = D3DKMTSetProcessSchedulingPriorityClass(
            process,
            D3DKMT_SCHEDULINGPRIORITYCLASS_BELOW_NORMAL,
        );
        let _ = CloseHandle(process);
        result.ok()
    };
    let mut result = below();
    for _ in 0..40 {
        if result.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        result = below();
    }
    tracing::warn!("[Android] Sin prioridad baja en la tarjeta gráfica: {result:?}");
}

/// A free port of this computer.
pub fn free_port() -> std::io::Result<u16> {
    std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()
        .map(|address| address.port())
}

/// QEMU has closed by itself, with its reason.
#[derive(Debug)]
pub struct Closed(String);

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Closed {}

/// What Android draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graphics {
    /// The graphics card, through ANGLE.
    Card,
    /// The processor: much slower, but it works in any computer.
    Processor,
}

impl Graphics {
    /// The side of the square of the screen: Full HD if it is cheap.
    pub fn side(self) -> u32 {
        match self {
            Self::Card => 1920,
            Self::Processor => 1600,
        }
    }

    /// Drawing with the processor needs more: two thirds of the ones of the computer.
    fn processors(self) -> usize {
        let all = std::thread::available_parallelism().map_or(4, |count| count.get());
        match self {
            Self::Card => 4.min(all),
            Self::Processor => (all * 2 / 3).clamp(4, 8).min(all),
        }
    }
}

pub struct Machine {
    child: tokio::sync::Mutex<Child>,
    orders: tokio::sync::Mutex<WriteHalf<NamedPipeClient>>,
    /// What QEMU complained about.
    errors: Arc<Mutex<String>>,
    pub graphics: Graphics,
    pub adb_port: u16,
    pub screen_port: u16,
    /// Of the screen, new each time.
    pub password: String,
}

impl Machine {
    /// `folder`: the one of its disks, inside `directory()`.
    pub async fn start(job: &Job, folder: &str, graphics: Graphics) -> anyhow::Result<Self> {
        // Of the orders: only this process knows its name
        let pipe = format!("wavyn-droid-{}", uuid::Uuid::new_v4().simple());
        let (adb_port, screen_port) = (free_port()?, free_port()?);
        // QEMU counts the ports of the screen from 5900
        let display = screen_port
            .checked_sub(5900)
            .context(tr!("droid.desktop.android.noPorts"))?;
        // The rules of this Android only let the apps use the card in a few slots: 1, 2, 3 and 1e
        let side = graphics.side();
        let screen = format!("xres={side},yres={side},addr=0x1e");

        let mut command = command(&program("qemu-system-x86_64.exe"));
        command
            .current_dir(directory())
            // ANGLE uses Direct3D unless told otherwise: with this emulator, slower than the processor
            .env("ANGLE_DEFAULT_PLATFORM", "gl")
            .args(["-L", "emulator/share/qemu"])
            .args(["-name", "Wavyn - Droid", "-nodefaults", "-no-user-config"])
            .args(["-accel", "whpx", "-machine", "q35", "-cpu", "max"])
            .args([
                "-smp",
                &graphics.processors().to_string(),
                "-m",
                &MEMORY.to_string(),
                "-vga",
                "none",
            ])
            .args([
                "-drive",
                "if=pflash,unit=0,format=raw,readonly=on,file=emulator/share/qemu/edk2-x86_64-code.fd",
                "-drive",
                &format!("if=pflash,unit=1,format=raw,file={folder}/{VARIABLES}"),
            ]);
        for (index, id) in ["vda", "vdb"].iter().enumerate() {
            command
                .arg("-drive")
                .arg(format!(
                    "if=none,id={id},format=qcow2,file={folder}/{}",
                    DISKS[index]
                ))
                .arg("-device")
                .arg(format!("virtio-blk-pci,drive={id},bootindex={index}"));
        }
        command
            .arg("-netdev")
            .arg(format!(
                "user,id=net0,hostfwd=tcp:127.0.0.1:{adb_port}-:5555"
            ))
            .args(["-device", "virtio-net-pci,netdev=net0"])
            .args(["-device", "qemu-xhci,id=usb"])
            .args(["-device", "usb-tablet,bus=usb.0"])
            .args(["-device", "usb-kbd,bus=usb.0"])
            .args(["-device", "virtio-rng-pci"])
            .args(match graphics {
                Graphics::Card => vec![
                    "-device".into(),
                    format!("virtio-gpu-gl-pci,{screen}"),
                    "-display".into(),
                    "egl-headless".into(),
                ],
                Graphics::Processor => vec!["-device".into(), format!("virtio-gpu-pci,{screen}")],
            })
            // Several pages show it at once: the window, a dock of OBS, an overlay
            .arg("-vnc")
            .arg(format!(
                "127.0.0.1:{display},password=on,share=force-shared"
            ))
            .arg("-chardev")
            .arg(format!("pipe,id=orders,path={pipe}"))
            .args(["-object", "monitor-qmp,id=control,chardev=orders"])
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .context(tr!("droid.desktop.android.cantOpenEmulator"))?;
        job.add(&child)?;
        if let (Graphics::Card, Some(id)) = (graphics, child.id()) {
            tokio::spawn(give_way(id));
        }

        let errors = Arc::new(Mutex::new(String::new()));
        tokio::spawn(read(
            child.stderr.take().context("stderr")?,
            errors.clone(),
            false,
        ));
        let (answers, orders) = tokio::io::split(open_pipe(&pipe, &mut child, &errors).await?);
        tokio::spawn(read(answers, errors.clone(), true));

        // VNC only uses 8 characters
        let password = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();
        let machine = Self {
            orders: tokio::sync::Mutex::new(orders),
            child: tokio::sync::Mutex::new(child),
            errors,
            graphics,
            adb_port,
            screen_port,
            password,
        };
        machine.order("qmp_capabilities", json!({})).await?;
        let secret = json!({ "protocol": "vnc", "password": machine.password });
        machine.order("set_password", secret).await?;
        Ok(machine)
    }

    async fn order(&self, name: &str, arguments: Value) -> anyhow::Result<()> {
        let line = json!({ "execute": name, "arguments": arguments }).to_string() + "\n";
        let mut orders = self.orders.lock().await;
        orders.write_all(line.as_bytes()).await?;
        orders.flush().await?;
        Ok(())
    }

    pub async fn is_running(&self) -> bool {
        matches!(self.child.lock().await.try_wait(), Ok(None))
    }

    /// Fails if it is no longer running, with the reason.
    pub async fn check(&self) -> anyhow::Result<()> {
        if self.is_running().await {
            return Ok(());
        }
        Err(closed(&self.errors))
    }

    /// Closes it, with what it had to write to its disks already written.
    pub async fn close(&self) {
        let _ = self.order("quit", json!({})).await;
        self.finish(Duration::from_secs(20)).await;
    }

    /// Waits for it to turn off by itself; if it doesn't, closes it.
    pub async fn finish(&self, limit: Duration) {
        let mut child = self.child.lock().await;
        if tokio::time::timeout(limit, child.wait()).await.is_err() {
            tracing::warn!("[Android] No se apaga: se cierra.");
            let _ = child.kill().await;
        }
    }
}

/// It is no longer running: why.
fn closed(errors: &Mutex<String>) -> anyhow::Error {
    let errors = errors.lock().unwrap_or_else(|e| e.into_inner());
    let errors = errors.trim();
    if errors.to_lowercase().contains("whpx") {
        return anyhow::anyhow!(
            "{}",
            tr!("droid.desktop.android.noVirtualization", errors = errors)
        );
    }
    Closed(format!("{} {errors}", tr!("droid.desktop.android.closed"))).into()
}

/// QEMU creates it when it starts.
async fn open_pipe(
    name: &str,
    child: &mut Child,
    errors: &Mutex<String>,
) -> anyhow::Result<NamedPipeClient> {
    let path = format!(r"\\.\pipe\{name}");
    for _ in 0..100 {
        if let Ok(pipe) = ClientOptions::new().open(&path) {
            return Ok(pipe);
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return Err(closed(errors));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    anyhow::bail!(tr!("droid.desktop.android.emulatorNotResponding"))
}

/// `answers`: the ones to the orders, where only the errors matter.
async fn read(from: impl AsyncRead + Unpin, errors: Arc<Mutex<String>>, answers: bool) {
    let mut lines = BufReader::new(from).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if answers && !line.contains("\"error\"") {
            continue;
        }
        // Without the path of the program
        let line = line
            .split_once(".exe: ")
            .map_or(line.as_str(), |(_, text)| text);
        // The formats of image the card doesn't have: each one is tried when starting
        if line.starts_with("warning:") || line.contains("renderergl_utils") {
            tracing::debug!("[QEMU] {line}");
            continue;
        }
        tracing::warn!("[QEMU] {line}");
        let mut errors = errors.lock().unwrap_or_else(|e| e.into_inner());
        if errors.len() < 4000 {
            errors.push_str(line);
            errors.push('\n');
        }
    }
}
