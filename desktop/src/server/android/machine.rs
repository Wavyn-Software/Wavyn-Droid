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
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};

use super::screen::SIDE;
use crate::server::paths;

/// In MB.
const MEMORY: u32 = 1536;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Android draws its screen with the processor: with fewer it isn't smooth. Two thirds of the ones of the computer.
fn processors() -> usize {
    let all = std::thread::available_parallelism().map_or(4, |count| count.get());
    (all * 2 / 3).clamp(4, 8).min(all)
}

/// The streaming and the games go first.
const BELOW_NORMAL_PRIORITY: u32 = 0x4000;

const DISKS: [&str; 2] = ["vda.qcow2", "vdb.qcow2"];

/// %LOCALAPPDATA%\Wavyn-Droid\Android: `emulator` (QEMU and adb), `system` (Android ready to use, it never changes) and
/// `device` (what changes over it: the apps and their data).
fn directory() -> PathBuf {
    paths::local().join("Android")
}

pub fn program(name: &str) -> PathBuf {
    directory().join("emulator").join("bin").join(name)
}

pub fn installed() -> bool {
    let system = directory().join("system");
    ["qemu-system-x86_64.exe", "qemu-img.exe", "adb.exe"]
        .iter()
        .all(|name| program(name).is_file())
        && DISKS.iter().all(|disk| system.join(disk).is_file())
}

pub fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}

/// Creates the disks of the device if there are none. Returns whether they are new.
pub async fn prepare() -> anyhow::Result<bool> {
    let (system, device) = (directory().join("system"), directory().join("device"));
    if DISKS.iter().all(|disk| device.join(disk).is_file()) {
        return Ok(false);
    }
    tokio::fs::create_dir_all(&device).await?;
    tokio::fs::copy(system.join("vars.fd"), device.join("vars.fd")).await?;
    for disk in DISKS {
        let output = command(&program("qemu-img.exe"))
            .args(["create", "-q", "-f", "qcow2", "-F", "qcow2", "-b"])
            .arg(system.join(disk))
            .arg(device.join(disk))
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

/// A free port of this computer.
pub fn free_port() -> std::io::Result<u16> {
    std::net::TcpListener::bind(("127.0.0.1", 0))?
        .local_addr()
        .map(|address| address.port())
}

pub struct Machine {
    child: tokio::sync::Mutex<Child>,
    orders: tokio::sync::Mutex<WriteHalf<NamedPipeClient>>,
    /// What QEMU complained about.
    errors: Arc<Mutex<String>>,
    pub adb_port: u16,
    pub screen_port: u16,
    /// Of the screen, new each time.
    pub password: String,
}

impl Machine {
    pub async fn start(job: &Job) -> anyhow::Result<Self> {
        let device = directory().join("device");
        let share = directory().join("emulator").join("share").join("qemu");
        // Of the orders: only this process knows its name
        let pipe = format!("wavyn-droid-{}", uuid::Uuid::new_v4().simple());
        let (adb_port, screen_port) = (free_port()?, free_port()?);
        // QEMU counts the ports of the screen from 5900
        let display = screen_port
            .checked_sub(5900)
            .context(tr!("droid.desktop.android.noPorts"))?;
        // A comma separates the options of QEMU: in a path it goes twice
        let path = |path: PathBuf| path.to_string_lossy().replace(',', ",,");
        let disk = |name: &str| path(device.join(name));
        let firmware = path(share.join("edk2-x86_64-code.fd"));

        let mut command = command(&program("qemu-system-x86_64.exe"));
        command
            .arg("-L")
            .arg(&share)
            .args(["-name", "Wavyn - Droid", "-nodefaults", "-no-user-config"])
            .args(["-accel", "whpx", "-machine", "q35", "-cpu", "max"])
            .args([
                "-smp",
                &processors().to_string(),
                "-m",
                &MEMORY.to_string(),
                "-vga",
                "none",
            ])
            .arg("-drive")
            .arg(format!(
                "if=pflash,unit=0,format=raw,readonly=on,file={firmware}"
            ))
            .arg("-drive")
            .arg(format!(
                "if=pflash,unit=1,format=raw,file={}",
                disk("vars.fd")
            ));
        for (index, id) in ["vda", "vdb"].iter().enumerate() {
            command
                .arg("-drive")
                .arg(format!(
                    "if=none,id={id},format=qcow2,file={}",
                    disk(DISKS[index])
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
            .arg("-device")
            .arg(format!("virtio-gpu-pci,xres={SIDE},yres={SIDE}"))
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

        let errors = Arc::new(Mutex::new(String::new()));
        tokio::spawn(read(
            child.stderr.take().context("stderr")?,
            errors.clone(),
            false,
        ));
        let (answers, orders) = tokio::io::split(open_pipe(&pipe).await?);
        tokio::spawn(read(answers, errors.clone(), true));

        // VNC only uses 8 characters
        let password = uuid::Uuid::new_v4().simple().to_string()[..8].to_string();
        let machine = Self {
            orders: tokio::sync::Mutex::new(orders),
            child: tokio::sync::Mutex::new(child),
            errors,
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

    /// The menu it starts with waits several seconds for a key.
    pub async fn skip_menu(&self) {
        let enter = json!({ "keys": [{ "type": "qcode", "data": "ret" }] });
        for _ in 0..20 {
            if self.order("send-key", enter.clone()).await.is_err() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    }

    /// Touches a point of the square.
    pub async fn tap(&self, x: u32, y: u32) -> anyhow::Result<()> {
        let axis = |name: &str, at: u32| json!({ "type": "abs", "data": { "axis": name, "value": at * 0x7fff / SIDE } });
        let button =
            |down: bool| json!({ "type": "btn", "data": { "down": down, "button": "left" } });
        for events in [
            json!([axis("x", x), axis("y", y)]),
            json!([button(true)]),
            json!([button(false)]),
        ] {
            self.order("input-send-event", json!({ "events": events }))
                .await?;
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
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
        let errors = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        let errors = errors.trim();
        if errors.to_lowercase().contains("whpx") {
            anyhow::bail!(
                "{}",
                tr!("droid.desktop.android.noVirtualization", errors = errors)
            );
        }
        anyhow::bail!("{} {errors}", tr!("droid.desktop.android.closed"))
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

/// QEMU creates it when it starts.
async fn open_pipe(name: &str) -> anyhow::Result<NamedPipeClient> {
    let path = format!(r"\\.\pipe\{name}");
    for _ in 0..100 {
        if let Ok(pipe) = ClientOptions::new().open(&path) {
            return Ok(pipe);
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
        if line.starts_with("warning:") {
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
