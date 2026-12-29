//! What is done once in each computer: downloading the emulator and Android (download.rs), and preparing the disks of
//! Android so that they take the orders of Wavyn, and only those.
//!
//! Android asks on its screen whether it can trust a computer. Instead, its recovery (that takes orders without asking,
//! only while this lasts) adds the key of this computer, created here, to the ones Android already trusts.

use crate::i18n::tr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::Context;

use super::adb::Adb;
use super::download::{self, ADB, ANDROID, EMULATOR, Package, RECOVERY};
use super::machine::{self, DISKS, Graphics, Job, Machine, VARIABLES, directory};
use crate::server::files;

/// The downloads and what comes out of them, with room to spare.
const DISK: u64 = 8 << 30;
const RECOVERY_LIMIT: Duration = Duration::from_secs(120);

/// Of the disk of Android (`ANDROID`: always the same one), in bytes.
const MISC: u64 = 8_914_944 * 512;
const RECOVERY_PARTITION: u64 = 9_216_000 * 512;
const PERSIST: u64 = 9_609_216 * 512;
const PERSIST_SIZE: u64 = 16 << 20;

/// The first 4 KB of `misc` tell the next start to go to the recovery.
const TO_RECOVERY: &[u8] = b"boot-recovery";

const GRUB_HEADER: &[u8] = b"# GRUB Environment Block\n";
const GRUB_SIZE: usize = 1024;

/// `product` is inside `super`: where, and its size. It has the keys Android trusts.
const SCRIPT: &str = "set -e
mkdir -p /mnt/p
L=$(losetup -f)
losetup -o 41943040 -S 705859584 $L /dev/block/by-name/super
mount -t ext4 -o rw $L /mnt/p
cd /mnt/p/etc
mkdir -p security
cp /tmp/adbkey.pub security/adb_keys
chmod 755 security
chmod 644 security/adb_keys
printf '\\npersist.sys.usb.config=adb\\n' >> build.prop
chcon u:object_r:system_file:s0 security security/adb_keys
cd /
umount /mnt/p
cd /mnt/vendor/_persist
grub-editenv grubenv set android_insecure_adb=0 android_nobootanim=1 android_zram=1
dd if=/dev/zero of=/dev/block/by-name/misc bs=4096 count=1 2>/dev/null
sync
echo done";

fn system() -> PathBuf {
    directory().join("system")
}

fn has_system() -> bool {
    DISKS.iter().all(|disk| system().join(disk).is_file())
}

/// Next to each program, the version it is.
fn is_current(folder: &str, package: &Package) -> bool {
    std::fs::read_to_string(directory().join(folder).join("version"))
        .is_ok_and(|version| version == package.sha256)
}

/// Whether the Android of this version of Wavyn is the one in this computer.
pub fn has_new_system() -> bool {
    has_system() && is_current("system", &ANDROID)
}

/// Whether Android has to be downloaded to start. If there is an older one in use, it works until the new one replaces it
/// (upgrade.rs).
fn needs_system() -> bool {
    !has_system() || (!has_new_system() && !machine::has_device())
}

/// Whether everything is in this computer.
pub fn installed() -> bool {
    !needs_system() && is_current("emulator", &EMULATOR) && is_current("adb", &ADB)
}

/// Downloads what is missing, and `upgrade`, the new Android. `progress` receives the bytes downloaded and the total.
pub async fn download(upgrade: bool, progress: impl Fn(u64, u64)) -> anyhow::Result<()> {
    let mut missing = Vec::new();
    if !is_current("emulator", &EMULATOR) {
        missing.push(&EMULATOR);
    }
    if !is_current("adb", &ADB) {
        missing.push(&ADB);
    }
    if upgrade || needs_system() {
        tokio::fs::create_dir_all(directory()).await?;
        let free = files::free_disk(&directory()).unwrap_or(u64::MAX);
        anyhow::ensure!(
            free >= DISK,
            "{}",
            tr!("droid.desktop.download.noSpace", size = DISK >> 30)
        );
        missing.extend([&RECOVERY, &ANDROID]);
    }
    let total = missing.iter().map(|package| package.size).sum();
    let done = AtomicU64::new(0);
    for package in missing {
        package
            .get(&downloads(), &|new| {
                progress(done.fetch_add(new, Ordering::Relaxed) + new, total);
            })
            .await?;
    }
    Ok(())
}

fn downloads() -> PathBuf {
    directory().join("downloads")
}

fn downloaded(package: &Package) -> PathBuf {
    downloads().join(package.name())
}

/// Puts what was downloaded in its place.
pub async fn unpack() -> anyhow::Result<()> {
    if !is_current("emulator", &EMULATOR) {
        program("emulator", &EMULATOR, |path| Some(path.into())).await?;
    }
    if !is_current("adb", &ADB) {
        program("adb", &ADB, |path| {
            let name = path.strip_prefix("platform-tools/")?;
            ["adb.exe", "AdbWinApi.dll", "AdbWinUsbApi.dll", "NOTICE.txt"]
                .contains(&name)
                .then(|| name.into())
        })
        .await?;
    }
    if needs_system() {
        android().await?;
        replace(&directory().join("system.new"), &system()).await?;
    }
    clean().await;
    Ok(())
}

/// The downloads aren't needed anymore.
pub async fn clean() {
    let _ = tokio::fs::remove_dir_all(downloads()).await;
}

async fn program(
    folder: &str,
    package: &Package,
    wanted: fn(&str) -> Option<PathBuf>,
) -> anyhow::Result<()> {
    let new = directory().join(format!("{folder}.new"));
    let _ = tokio::fs::remove_dir_all(&new).await;
    download::extract(downloaded(package), new.clone(), wanted).await?;
    tokio::fs::write(new.join("version"), package.sha256).await?;
    replace(&new, &directory().join(folder)).await
}

async fn replace(new: &Path, folder: &Path) -> anyhow::Result<()> {
    if folder.exists() {
        tokio::fs::remove_dir_all(folder).await?;
    }
    move_to(new, folder).await
}

/// The programs that have just ended, and the antivirus, can still have the files open for a moment.
pub async fn move_to(from: &Path, to: &Path) -> anyhow::Result<()> {
    let mut attempt = 0;
    while let Err(e) = tokio::fs::rename(from, to).await {
        attempt += 1;
        if attempt == 20 {
            return Err(e).with_context(|| from.display().to_string());
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Ok(())
}

/// The disks of Android, ready to use, in `system.new`.
pub async fn android() -> anyhow::Result<()> {
    let folder = directory().join("system.new");
    let _ = tokio::fs::remove_dir_all(&folder).await;
    download::extract(downloaded(&ANDROID), folder.clone(), |path| {
        let (folder, name) = path.rsplit_once('/')?;
        (folder.ends_with(".utm/Data") && (DISKS.contains(&name) || name == "efi_vars.fd"))
            .then(|| name.into())
    })
    .await?;
    machine::image(&[
        "convert",
        "-O",
        "raw",
        "system.new/efi_vars.fd",
        &format!("system.new/{VARIABLES}"),
    ])
    .await?;
    tokio::fs::remove_file(folder.join("efi_vars.fd")).await?;

    let recovery = tokio::fs::read(downloaded(&RECOVERY)).await?;
    let disk = format!("system.new/{}", DISKS[0]);
    write(&disk, RECOVERY_PARTITION, recovery).await?;
    write(&disk, MISC, TO_RECOVERY.to_vec()).await?;
    let data = read(&disk, PERSIST, PERSIST_SIZE).await?;
    let options = [("android_insecure_adb", "1"), ("grub_timeout", "0")];
    let (at, data) = set_grub(data, &options).context("grubenv")?;
    write(&disk, PERSIST + at, data).await?;

    in_recovery().await?;
    tokio::fs::write(folder.join("version"), ANDROID.sha256).await?;
    Ok(())
}

/// A part of a disk, for `qemu-img`.
fn part(disk: &str, offset: u64, size: u64) -> String {
    format!(
        "driver=raw,offset={offset},size={size},file.driver=qcow2,file.file.driver=file,\
         file.file.filename={disk}"
    )
}

pub async fn read(disk: &str, offset: u64, size: u64) -> anyhow::Result<Vec<u8>> {
    let part = part(disk, offset, size);
    machine::image(&["convert", "-O", "raw", "--image-opts", &part, "part.img"]).await?;
    let file = directory().join("part.img");
    let data = tokio::fs::read(&file).await?;
    tokio::fs::remove_file(&file).await?;
    Ok(data)
}

pub async fn write(disk: &str, offset: u64, mut data: Vec<u8>) -> anyhow::Result<()> {
    data.resize(data.len().next_multiple_of(4096), 0);
    let file = directory().join("part.img");
    tokio::fs::write(&file, &data).await?;
    machine::image(&[
        "convert",
        "-n",
        "-f",
        "raw",
        "part.img",
        "--target-image-opts",
        &part(disk, offset, data.len() as u64),
    ])
    .await?;
    tokio::fs::remove_file(&file).await?;
    Ok(())
}

/// Changes the options of the menu Android starts with. Returns only the piece of the disk that changes, and where it is.
fn set_grub(mut disk: Vec<u8>, options: &[(&str, &str)]) -> Option<(u64, Vec<u8>)> {
    let at = disk
        .windows(GRUB_HEADER.len())
        .position(|piece| piece == GRUB_HEADER)?;
    let block = disk.get_mut(at..at + GRUB_SIZE)?;
    let text = std::str::from_utf8(&block[GRUB_HEADER.len()..]).ok()?;
    let mut lines: Vec<String> = text
        .trim_end_matches('#')
        .lines()
        .filter(|line| {
            let name = line.split('=').next().unwrap_or_default();
            !options.iter().any(|(option, _)| *option == name)
        })
        .map(str::to_string)
        .collect();
    lines.extend(
        options
            .iter()
            .map(|(name, value)| format!("{name}={value}")),
    );
    let mut new = GRUB_HEADER.to_vec();
    new.extend((lines.join("\n") + "\n").bytes());
    if new.len() > GRUB_SIZE {
        return None;
    }
    new.resize(GRUB_SIZE, b'#');
    block.copy_from_slice(&new);
    let start = at & !4095;
    let end = (at + GRUB_SIZE).next_multiple_of(4096).min(disk.len());
    Some((start as u64, disk[start..end].to_vec()))
}

async fn in_recovery() -> anyhow::Result<()> {
    super::adb::create_key().await?;
    let job = Job::new()?;
    let machine = Machine::start(&job, "system.new", Graphics::Processor).await?;
    let adb = Adb::start(&job, machine.adb_port)?;
    adb.wait(&machine, RECOVERY_LIMIT, "id -u", "0").await?;
    adb.push(&super::adb::key().with_extension("pub"), "/tmp/adbkey.pub")
        .await?;
    let answer = adb.shell(SCRIPT).await?;
    anyhow::ensure!(answer.ends_with("done"), "{answer}");
    machine.close().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_of_grub_change_in_place() {
        let mut block = b"# GRUB Environment Block\ngrub_timeout=5\nquiet=1\n".to_vec();
        block.resize(GRUB_SIZE, b'#');
        let mut disk = vec![7; 5000];
        disk.extend(&block);
        disk.resize(20_000, 7);

        let (at, piece) = set_grub(disk, &[("grub_timeout", "0"), ("new", "1")]).unwrap();
        assert_eq!((at, piece.len()), (4096, 4096));
        let text = &piece[5000 - 4096..][..GRUB_SIZE];
        assert!(text.starts_with(b"# GRUB Environment Block\nquiet=1\ngrub_timeout=0\nnew=1\n##"));
        assert!(text.ends_with(b"#"));
        assert_eq!((piece[0], piece[4095]), (7, 7));

        assert!(set_grub(vec![0; 4096], &[]).is_none());
    }
}
